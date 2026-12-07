//! Protected layers (B3.7, BR-CAD-05): stock routes, water points, grazing areas, forests and shrines that no
//! parcel may take. A parcel overlapping a `block` layer is refused; one overlapping an `escalate` layer is
//! recorded in conflict and a case goes to the Payam Land Council (US-PLC-05, s.66 to s.68).

use laravel::db;
use serde::Serialize;
use serde_json::Value;

use crate::actions::rule_sets;

pub const KINDS: [&str; 5] = ["stock_route", "water_point", "grazing_area", "forest", "shrine"];

/// Pastoral access is escalated to the PLC, who may agree a crossing; forests and shrines are refused outright.
fn default_rule(kind: &str) -> &'static str {
    match kind {
        "stock_route" | "water_point" | "grazing_area" => "escalate",
        _ => "block",
    }
}

/// A protected layer a boundary overlaps by more than the overlap tolerance.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Hit {
    pub layer_id: i64,
    pub code: String,
    pub kind: String,
    pub name: String,
    pub rule: String,
    pub overlap_m2: f64,
}

/// The protected layers a boundary takes in, beyond the rule set's overlap tolerance; blocking layers first.
pub async fn overlaps(boundary_wkt: &str) -> laravel::Result<Vec<Hit>> {
    let thresholds = rule_sets::current().await?.thresholds();
    let hits: Vec<Hit> = db::query!(
        "SELECT layer.id AS layer_id, layer.code, layer.kind, layer.name, layer.rule,
                postgis.ST_Area(postgis.ST_Intersection(layer.zone, candidate.g)::postgis.geography) AS overlap_m2
         FROM protected_layers AS layer, (SELECT postgis.ST_GeomFromText({boundary_wkt}, 4326) AS g) AS candidate
         WHERE postgis.ST_Intersects(layer.zone, candidate.g)
         ORDER BY layer.rule = 'block' DESC, overlap_m2 DESC"
    )
    .select_as()
    .await?;

    Ok(hits
        .into_iter()
        .filter(|hit| thresholds.is_overlap_conflict(hit.overlap_m2))
        .collect())
}

/// Why the boundary is refused, when it takes in a layer whose rule is to block.
pub fn refusal(hits: &[Hit]) -> Option<&'static str> {
    let blocking = hits.iter().find(|hit| hit.rule == "block")?;

    Some(match blocking.kind.as_str() {
        "stock_route" => "the boundary takes in a protected stock route",
        "water_point" => "the boundary takes in a protected water point",
        "grazing_area" => "the boundary takes in a protected grazing area",
        "forest" => "the boundary takes in a protected forest",
        _ => "the boundary takes in a protected shrine",
    })
}

/// Opens a case for the Payam Land Council for every escalated layer the parcel overlaps.
pub async fn escalate(parcel_id: &str, hits: &[Hit]) -> laravel::Result<()> {
    for hit in hits.iter().filter(|hit| hit.rule == "escalate") {
        let (layer_id, overlap_m2) = (hit.layer_id, hit.overlap_m2);

        db::query!(
            "INSERT INTO protected_layer_conflicts (parcel_id, protected_layer_id, overlap_m2)
             VALUES (CAST({parcel_id} AS uuid), {layer_id}, {overlap_m2})
             ON CONFLICT DO NOTHING"
        )
        .insert()
        .await?;
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Layer {
    pub code: String,
    pub kind: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub rule: String,
    pub buffer_m: f64,
    pub area_m2: f64,
}

pub async fn all() -> laravel::Result<Vec<Layer>> {
    db::query!(
        "SELECT code, kind, name, name_ar, rule, buffer_m,
                postgis.ST_Area(zone::postgis.geography) AS area_m2
         FROM protected_layers ORDER BY kind, code"
    )
    .select_as()
    .await
}

/// A parcel held for the PLC because it overlaps a stock route, water point or grazing area.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Case {
    pub id: i64,
    pub parcel_id: String,
    pub layer_code: String,
    pub layer_kind: String,
    pub layer_name: String,
    pub overlap_m2: f64,
    pub created_at: String,
}

pub async fn open_cases() -> laravel::Result<Vec<Case>> {
    db::query!(
        "SELECT conflict.id, conflict.parcel_id::text AS parcel_id, layer.code AS layer_code,
                layer.kind AS layer_kind, layer.name AS layer_name, conflict.overlap_m2,
                to_char(conflict.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM protected_layer_conflicts AS conflict
         JOIN protected_layers AS layer ON layer.id = conflict.protected_layer_id
         WHERE conflict.status = 'open'
         ORDER BY conflict.created_at, conflict.id"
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

/// Adds or updates layers from a GeoJSON FeatureCollection whose features carry `code`, `kind`, `name_en`,
/// `name_ar`, and optionally `rule` and `buffer_m` (needed for a route or point, which has no area of its own).
pub async fn import(geojson: &str) -> laravel::Result<Imported> {
    let collection: Value =
        serde_json::from_str(geojson).map_err(|error| laravel::Error::msg(format!("not GeoJSON: {error}")))?;
    let Some(features) = collection.get("features").and_then(Value::as_array) else {
        return Err(laravel::Error::msg("not a GeoJSON FeatureCollection"));
    };

    let mut imported = Imported::default();
    for (index, feature) in features.iter().enumerate() {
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
    let (Some(code), Some(kind), Some(name)) = (text("code"), text("kind"), text("name_en")) else {
        return Err("code, kind and name_en are required".into());
    };
    if !KINDS.contains(&kind.as_str()) {
        return Err(format!(
            "\"{kind}\" is not a stock_route, water_point, grazing_area, forest or shrine"
        ));
    }
    let rule = text("rule").unwrap_or_else(|| default_rule(&kind).to_string());
    if rule != "block" && rule != "escalate" {
        return Err(format!("\"{rule}\" is not block or escalate"));
    }
    let buffer_m = feature
        .pointer("/properties/buffer_m")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if !buffer_m.is_finite() || buffer_m < 0.0 {
        return Err("buffer_m must be a positive number of metres".into());
    }
    let name_ar = text("name_ar");
    let Some(geometry) = feature
        .get("geometry")
        .filter(|geometry| !geometry.is_null())
        .map(Value::to_string)
    else {
        return Err("it has no geometry".into());
    };

    let saved = db::transaction(async |tx| {
        db::query!(
            tx,
            "INSERT INTO protected_layers (code, kind, name, name_ar, rule, buffer_m, geometry, zone)
             SELECT {code}, {kind}, {name}, {name_ar}, {rule}, {buffer_m}, source.g,
                    postgis.ST_Multi(postgis.ST_CollectionExtract(
                        CASE WHEN {buffer_m} > 0
                            THEN postgis.ST_Buffer(source.g::postgis.geography, {buffer_m})::postgis.geometry
                            ELSE source.g END, 3))
             FROM (SELECT postgis.ST_SetSRID(postgis.ST_GeomFromGeoJSON({geometry}), 4326) AS g) AS source
             ON CONFLICT (code) DO UPDATE SET kind = EXCLUDED.kind, name = EXCLUDED.name,
                 name_ar = EXCLUDED.name_ar, rule = EXCLUDED.rule, buffer_m = EXCLUDED.buffer_m,
                 geometry = EXCLUDED.geometry, zone = EXCLUDED.zone"
        )
        .insert()
        .await
    })
    .await;

    saved.map(|_| ()).map_err(|error| database_refusal(&error.to_string()))
}

/// The database's reason for refusing a layer, without the driver's wrapping.
fn database_refusal(error: &str) -> String {
    let reason = error.rsplit("error returned from database: ").next().unwrap_or(error);
    if reason.contains("protected_layers_zone_check") {
        "a route or point needs a buffer_m, so it covers an area".into()
    } else if reason.contains("protected_layers_geometry_check") || reason.contains("GeoJSON") {
        "its geometry is not valid".into()
    } else {
        reason.trim().to_string()
    }
}
