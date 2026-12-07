//! Administrative units and their boundaries (B3.4): state, county, payam and boma, imported from GeoJSON,
//! and the units a parcel falls in, worked out from its geometry.

use laravel::db;
use serde::Serialize;
use serde_json::Value;

pub const LEVELS: [&str; 4] = ["state", "county", "payam", "boma"];

fn rank(level: &str) -> Option<usize> {
    LEVELS.iter().position(|candidate| *candidate == level)
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Unit {
    pub path: String,
    pub level: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub parent_path: Option<String>,
    pub has_boundary: bool,
}

/// Every unit, state first, then by code.
pub async fn all() -> laravel::Result<Vec<Unit>> {
    db::query!(
        "SELECT path, level, name, name_ar, parent_path, boundary IS NOT NULL AS has_boundary
         FROM admin_units ORDER BY admin_unit_rank(level), path"
    )
    .select_as()
    .await
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Imported {
    pub saved: usize,
    /// Features left out, by code (or position when there is none), with the reason.
    pub refused: Vec<(String, String)>,
}

/// Adds or updates units from a GeoJSON FeatureCollection whose features carry `code`, `level`, `name_en`,
/// `name_ar` and `parent`; parents are saved before their children whatever the file's order.
pub async fn import(geojson: &str) -> laravel::Result<Imported> {
    let collection: Value =
        serde_json::from_str(geojson).map_err(|error| laravel::Error::msg(format!("not GeoJSON: {error}")))?;
    let Some(features) = collection.get("features").and_then(Value::as_array) else {
        return Err(laravel::Error::msg("not a GeoJSON FeatureCollection"));
    };

    let mut imported = Imported::default();
    let mut ordered: Vec<(usize, &Value)> = Vec::new();
    for (index, feature) in features.iter().enumerate() {
        let level = feature
            .pointer("/properties/level")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match rank(level) {
            Some(rank) => ordered.push((rank, feature)),
            None => imported.refused.push((
                label(feature, index),
                format!("\"{level}\" is not a state, county, payam or boma"),
            )),
        }
    }
    ordered.sort_by_key(|(rank, _)| *rank);

    for (index, (_, feature)) in ordered.into_iter().enumerate() {
        match save(feature).await {
            Ok(()) => imported.saved += 1,
            Err(reason) => imported.refused.push((label(feature, index), reason)),
        }
    }

    Ok(imported)
}

fn label(feature: &Value, index: usize) -> String {
    feature
        .pointer("/properties/code")
        .and_then(Value::as_str)
        .map(String::from)
        .unwrap_or_else(|| format!("feature {}", index + 1))
}

async fn save(feature: &Value) -> Result<(), String> {
    let text = |key: &str| {
        feature
            .pointer(&format!("/properties/{key}"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(String::from)
    };
    let (Some(code), Some(level), Some(name)) = (text("code"), text("level"), text("name_en")) else {
        return Err("code, level and name_en are required".into());
    };
    let (name_ar, parent) = (text("name_ar"), text("parent"));
    let geometry = feature
        .get("geometry")
        .filter(|geometry| !geometry.is_null())
        .map(Value::to_string);

    let saved = db::transaction(async |tx| {
        db::query!(
            tx,
            "INSERT INTO admin_units (path, level, name, name_ar, parent_path, boundary)
             VALUES ({code}, {level}, {name}, {name_ar}, {parent},
                     postgis.ST_Multi(postgis.ST_SetSRID(postgis.ST_GeomFromGeoJSON({geometry}), 4326)))
             ON CONFLICT (path) DO UPDATE SET level = EXCLUDED.level, name = EXCLUDED.name,
                 name_ar = EXCLUDED.name_ar, parent_path = EXCLUDED.parent_path, boundary = EXCLUDED.boundary"
        )
        .insert()
        .await
    })
    .await;

    saved.map(|_| ()).map_err(|error| refusal(&error.to_string()))
}

/// The database's reason for refusing a unit, without the driver's wrapping.
fn refusal(error: &str) -> String {
    let reason = error.rsplit("error returned from database: ").next().unwrap_or(error);
    if reason.contains("admin_units_parent_path_fkey") {
        "its parent unit does not exist".into()
    } else if reason.contains("admin_units_boundary_check") || reason.contains("GeoJSON") {
        "its boundary is not a valid polygon".into()
    } else {
        reason.trim().to_string()
    }
}

/// A unit a parcel was placed in.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Placed {
    pub path: String,
    pub name: String,
}

/// A level at which the parcel crosses into more than one unit; the first holds the largest share.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Straddle {
    pub level: String,
    pub units: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Assignment {
    pub state: Option<Placed>,
    pub county: Option<Placed>,
    pub payam: Option<Placed>,
    pub boma: Option<Placed>,
    pub straddles: Vec<Straddle>,
}

impl Assignment {
    /// The most specific unit the parcel lies in.
    pub fn unit_path(&self) -> Option<&str> {
        [&self.boma, &self.payam, &self.county, &self.state]
            .into_iter()
            .flatten()
            .map(|placed| placed.path.as_str())
            .next()
    }
}

#[derive(Debug, Clone, PartialEq, db::FromRow)]
struct Candidate {
    path: String,
    level: String,
    name: String,
}

/// The units a boundary lies in, from the unit boundaries loaded; `None` when it lies in none of them
/// (or none are loaded). Where the parcel crosses a unit border, the unit holding most of it wins.
pub async fn assign(boundary_wkt: &str) -> laravel::Result<Option<Assignment>> {
    let candidates: Vec<Candidate> = db::query!(
        "SELECT unit.path, unit.level, unit.name
         FROM admin_units AS unit, (SELECT postgis.ST_GeomFromText({boundary_wkt}, 4326) AS g) AS parcel
         WHERE unit.boundary IS NOT NULL AND postgis.ST_Intersects(unit.boundary, parcel.g)
         ORDER BY admin_unit_rank(unit.level),
                  postgis.ST_Area(postgis.ST_Intersection(unit.boundary, parcel.g)::postgis.geography) DESC,
                  postgis.ST_Contains(unit.boundary, postgis.ST_PointOnSurface(parcel.g)) DESC,
                  unit.path"
    )
    .select_as()
    .await?;

    if candidates.is_empty() {
        return Ok(None);
    }

    let mut assignment = Assignment::default();
    for level in LEVELS {
        let at_level: Vec<&Candidate> = candidates.iter().filter(|unit| unit.level == level).collect();
        let Some(first) = at_level.first() else {
            continue;
        };
        let placed = Some(Placed {
            path: first.path.clone(),
            name: first.name.clone(),
        });
        match level {
            "state" => assignment.state = placed,
            "county" => assignment.county = placed,
            "payam" => assignment.payam = placed,
            _ => assignment.boma = placed,
        }
        if at_level.len() > 1 {
            assignment.straddles.push(Straddle {
                level: level.to_string(),
                units: at_level.iter().map(|unit| unit.path.clone()).collect(),
            });
        }
    }

    Ok(Some(assignment))
}

/// The units holding a point, state first.
pub async fn at_point(longitude: f64, latitude: f64) -> laravel::Result<Vec<Unit>> {
    db::query!(
        "SELECT path, level, name, name_ar, parent_path, true AS has_boundary
         FROM admin_units
         WHERE boundary IS NOT NULL
           AND postgis.ST_Contains(boundary, postgis.ST_SetSRID(postgis.ST_MakePoint({longitude}, {latitude}), 4326))
         ORDER BY admin_unit_rank(level)"
    )
    .select_as()
    .await
}
