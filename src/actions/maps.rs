//! The map viewer (B3.9): parcels, administrative units, zoning and protected layers as vector tiles, cut by
//! PostGIS itself so a county relay needs no tile server. Martin can later serve the same tile URLs.

use laravel::db;
use laravel::time::civil::Date;
use serde::Serialize;

/// Below this zoom a tile would hold too many parcels to be useful; the map shows units and zones instead.
pub const PARCELS_FROM_ZOOM: u32 = 10;

/// The deepest zoom tiles are cut for; the map stretches these tiles beyond it.
pub const MAX_ZOOM: u32 = 18;

/// South Sudan, for a register with nothing loaded yet: west, south, east, north.
const COUNTRY: [f64; 4] = [24.0, 3.4, 36.0, 12.3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Parcels,
    AdminUnits,
    Zoning,
    Protected,
}

impl Layer {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "parcels" => Some(Self::Parcels),
            "admin-units" => Some(Self::AdminUnits),
            "zoning" => Some(Self::Zoning),
            "protected" => Some(Self::Protected),
            _ => None,
        }
    }
}

/// A tile address in the web map grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    z: i32,
    x: i32,
    y: i32,
}

impl Tile {
    pub fn new(z: u32, x: u32, y: u32) -> Option<Self> {
        let side = 1u32 << z.min(MAX_ZOOM);
        if z > MAX_ZOOM || x >= side || y >= side {
            return None;
        }

        Some(Self {
            z: z as i32,
            x: x as i32,
            y: y as i32,
        })
    }
}

/// A parcel found by the map search, with its bounding box to fly to.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct ParcelHit {
    pub id: String,
    pub land_class: String,
    pub status: String,
    pub county: String,
    pub payam: String,
    pub boma: Option<String>,
    pub area_m2: f64,
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
    /// Who holds the parcel's ownership right, when one is registered.
    pub holder: Option<String>,
    /// How far the parcel lies from the searched point, for a search by coordinates.
    pub distance_m: Option<f64>,
}

/// What the map search found: parcels, and the point to mark when the officer typed coordinates.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchResult {
    pub point: Option<[f64; 2]>,
    pub parcels: Vec<ParcelHit>,
}

/// One layer's features within a tile, encoded as a Mapbox vector tile; empty when nothing falls inside.
/// With `zoning_on`, the zoning layer holds only the plans in force on that date; without it, every plan
/// that was not rejected.
pub async fn tile(layer: Layer, tile: Tile, zoning_on: Option<Date>) -> laravel::Result<Vec<u8>> {
    let Tile { z, x, y } = tile;

    let encoded = match layer {
        Layer::Parcels if (z as u32) < PARCELS_FROM_ZOOM => return Ok(Vec::new()),
        Layer::Parcels => {
            db::query!(
                "WITH bounds AS (SELECT postgis.ST_TileEnvelope({z}, {x}, {y}) AS tile)
                 SELECT postgis.ST_AsMVT(features, 'parcels', 4096, 'geom') FROM (
                     SELECT parcel.id::text AS id, parcel.status, parcel.land_class, parcel.county, parcel.payam,
                            parcel.boma, parcel.area_m2,
                            (SELECT party.name FROM rights AS r JOIN parties AS party ON party.id::text = r.party_ref
                             WHERE r.parcel_id = parcel.id AND r.status = 'live' AND r.is_ownership_class
                             LIMIT 1) AS holder,
                            postgis.ST_AsMVTGeom(postgis.ST_Transform(parcel.boundary, 3857), bounds.tile) AS geom
                     FROM parcels AS parcel, bounds
                     WHERE parcel.boundary OPERATOR(postgis.&&) postgis.ST_Transform(bounds.tile, 4326)
                 ) AS features WHERE geom IS NOT NULL"
            )
            .scalar::<Option<Vec<u8>>>()
            .await?
        }
        Layer::AdminUnits => {
            let deepest = deepest_unit_rank(z);
            db::query!(
                "WITH bounds AS (SELECT postgis.ST_TileEnvelope({z}, {x}, {y}) AS tile)
                 SELECT postgis.ST_AsMVT(features, 'admin_units', 4096, 'geom') FROM (
                     SELECT unit.path, unit.level, unit.name, unit.name_ar,
                            postgis.ST_AsMVTGeom(postgis.ST_Transform(unit.boundary, 3857), bounds.tile) AS geom
                     FROM admin_units AS unit, bounds
                     WHERE unit.boundary OPERATOR(postgis.&&) postgis.ST_Transform(bounds.tile, 4326)
                       AND admin_unit_rank(unit.level) <= {deepest}
                 ) AS features WHERE geom IS NOT NULL"
            )
            .scalar::<Option<Vec<u8>>>()
            .await?
        }
        Layer::Zoning => {
            let on = zoning_on.map(|date| date.to_string());
            db::query!(
                "WITH bounds AS (SELECT postgis.ST_TileEnvelope({z}, {x}, {y}) AS tile)
                 SELECT postgis.ST_AsMVT(features, 'zoning', 4096, 'geom') FROM (
                     SELECT zone.id, zone.land_use, zone.label, zone.plan_id::text AS plan_id,
                            plan.name AS plan_name, plan.status AS plan_status,
                            postgis.ST_AsMVTGeom(postgis.ST_Transform(zone.boundary, 3857), bounds.tile) AS geom
                     FROM zones AS zone JOIN zoning_plans AS plan ON plan.id = zone.plan_id, bounds
                     WHERE zone.boundary OPERATOR(postgis.&&) postgis.ST_Transform(bounds.tile, 4326)
                       AND CASE WHEN CAST({on} AS date) IS NULL THEN plan.status <> 'rejected'
                           ELSE plan.id IN (
                               SELECT DISTINCT ON (jurisdiction_path) id FROM zoning_plans
                               WHERE status = 'adopted' AND effective_from <= CAST({on} AS date)
                               ORDER BY jurisdiction_path, effective_from DESC
                           ) END
                 ) AS features WHERE geom IS NOT NULL"
            )
            .scalar::<Option<Vec<u8>>>()
            .await?
        }
        Layer::Protected => {
            db::query!(
                "WITH bounds AS (SELECT postgis.ST_TileEnvelope({z}, {x}, {y}) AS tile)
                 SELECT postgis.ST_AsMVT(features, 'protected', 4096, 'geom') FROM (
                     SELECT layer.code, layer.kind, layer.name, layer.name_ar, layer.rule,
                            postgis.ST_AsMVTGeom(postgis.ST_Transform(layer.zone, 3857), bounds.tile) AS geom
                     FROM protected_layers AS layer, bounds
                     WHERE layer.zone OPERATOR(postgis.&&) postgis.ST_Transform(bounds.tile, 4326)
                 ) AS features WHERE geom IS NOT NULL"
            )
            .scalar::<Option<Vec<u8>>>()
            .await?
        }
    };

    Ok(encoded.flatten().unwrap_or_default())
}

/// States show from afar, then counties, payams and bomas as the map closes in.
fn deepest_unit_rank(z: i32) -> i32 {
    match z {
        ..5 => 1,
        5..8 => 2,
        8..10 => 3,
        _ => 4,
    }
}

/// Parcels near typed coordinates, or matching typed text.
pub async fn search(text: &str) -> laravel::Result<SearchResult> {
    if let Some([lon, lat]) = parse_point(text) {
        return Ok(SearchResult {
            point: Some([lon, lat]),
            parcels: near_point(lon, lat).await?,
        });
    }

    Ok(SearchResult {
        point: None,
        parcels: matching(text).await?,
    })
}

/// Reads two numbers as a point, longitude first in the result. Typed as "latitude, longitude" (as phone maps
/// give them) or the other way round: within South Sudan the two cannot be confused, and elsewhere latitude is
/// taken to come first.
pub fn parse_point(text: &str) -> Option<[f64; 2]> {
    let numbers: Vec<f64> = text
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter(|part| !part.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [a, b] = numbers[..] else {
        return None;
    };
    if !text.contains('.') && !text.contains(',') {
        return None;
    }

    let looks_like_lat = |value: f64| (3.0..=13.0).contains(&value);
    let looks_like_lon = |value: f64| (23.0..=37.0).contains(&value);
    let [lon, lat] = if looks_like_lon(a) && looks_like_lat(b) {
        [a, b]
    } else {
        [b, a]
    };

    ((-180.0..=180.0).contains(&lon) && (-90.0..=90.0).contains(&lat)).then_some([lon, lat])
}

/// The parcel under the point, then the others within 200 m, nearest first.
async fn near_point(lon: f64, lat: f64) -> laravel::Result<Vec<ParcelHit>> {
    db::query!(
        "SELECT parcel.id::text AS id, parcel.land_class, parcel.status, parcel.county, parcel.payam, parcel.boma,
                parcel.area_m2, postgis.ST_XMin(parcel.boundary) AS west, postgis.ST_YMin(parcel.boundary) AS south,
                postgis.ST_XMax(parcel.boundary) AS east, postgis.ST_YMax(parcel.boundary) AS north,
                (SELECT party.name FROM rights AS r JOIN parties AS party ON party.id::text = r.party_ref
                 WHERE r.parcel_id = parcel.id AND r.status = 'live' AND r.is_ownership_class LIMIT 1) AS holder,
                postgis.ST_Distance(parcel.boundary::postgis.geography, point.g::postgis.geography) AS distance_m
         FROM parcels AS parcel,
              (SELECT postgis.ST_SetSRID(postgis.ST_MakePoint({lon}, {lat}), 4326) AS g) AS point
         WHERE postgis.ST_DWithin(parcel.boundary::postgis.geography, point.g::postgis.geography, 200)
         ORDER BY distance_m, parcel.id
         LIMIT 20"
    )
    .select_as()
    .await
}

/// Parcels whose ID starts with the text, whose holder's name contains it, or whose county, payam or boma
/// (in English or Arabic) contains it.
async fn matching(text: &str) -> laravel::Result<Vec<ParcelHit>> {
    let escaped = text
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let (prefix, contains) = (format!("{escaped}%"), format!("%{escaped}%"));

    db::query!(
        "WITH candidates AS (
             SELECT id AS parcel_id, 0 AS rank FROM parcels WHERE id::text ILIKE {prefix}
             UNION ALL
             SELECT r.parcel_id, 1 FROM parties AS party
             JOIN rights AS r ON r.party_ref = party.id::text AND r.status = 'live' AND r.is_ownership_class
             WHERE party.name ILIKE {contains}
             UNION ALL
             SELECT id, 2 FROM parcels WHERE county ILIKE {contains} OR payam ILIKE {contains} OR boma ILIKE {contains}
             UNION ALL
             SELECT parcel.id, 2 FROM parcels AS parcel
             JOIN admin_units AS unit
               ON parcel.admin_unit_path = unit.path OR parcel.admin_unit_path LIKE unit.path || '.%'
             WHERE unit.name ILIKE {contains} OR unit.name_ar ILIKE {contains}
         ), best AS (
             SELECT parcel_id, min(rank) AS rank FROM candidates GROUP BY parcel_id
             ORDER BY min(rank), parcel_id LIMIT 20
         )
         SELECT parcel.id::text AS id, parcel.land_class, parcel.status, parcel.county, parcel.payam, parcel.boma,
                parcel.area_m2, postgis.ST_XMin(parcel.boundary) AS west, postgis.ST_YMin(parcel.boundary) AS south,
                postgis.ST_XMax(parcel.boundary) AS east, postgis.ST_YMax(parcel.boundary) AS north,
                (SELECT party.name FROM rights AS r JOIN parties AS party ON party.id::text = r.party_ref
                 WHERE r.parcel_id = parcel.id AND r.status = 'live' AND r.is_ownership_class LIMIT 1) AS holder,
                NULL::double precision AS distance_m
         FROM best JOIN parcels AS parcel ON parcel.id = best.parcel_id
         ORDER BY best.rank, holder, parcel.county, parcel.payam, parcel.id"
    )
    .select_as()
    .await
}

pub async fn find_parcel(parcel_id: &str) -> laravel::Result<Option<ParcelHit>> {
    if laravel::str::Uuid::parse_str(parcel_id).is_err() {
        return Ok(None);
    }

    db::query!(
        "SELECT parcel.id::text AS id, parcel.land_class, parcel.status, parcel.county, parcel.payam, parcel.boma,
                parcel.area_m2, postgis.ST_XMin(parcel.boundary) AS west, postgis.ST_YMin(parcel.boundary) AS south,
                postgis.ST_XMax(parcel.boundary) AS east, postgis.ST_YMax(parcel.boundary) AS north,
                (SELECT party.name FROM rights AS r JOIN parties AS party ON party.id::text = r.party_ref
                 WHERE r.parcel_id = parcel.id AND r.status = 'live' AND r.is_ownership_class LIMIT 1) AS holder,
                NULL::double precision AS distance_m
         FROM parcels AS parcel WHERE parcel.id = CAST({parcel_id} AS uuid)"
    )
    .select_one_as()
    .await
}

/// What the register covers, to open the map on: every loaded unit boundary and parcel, or the whole country.
pub async fn extent() -> laravel::Result<[f64; 4]> {
    let bounds = db::query!(
        "SELECT postgis.ST_XMin(box) AS west, postgis.ST_YMin(box) AS south,
                postgis.ST_XMax(box) AS east, postgis.ST_YMax(box) AS north
         FROM (SELECT postgis.ST_Extent(g)::postgis.geometry AS box FROM (
             SELECT boundary AS g FROM admin_units WHERE boundary IS NOT NULL
             UNION ALL SELECT boundary FROM parcels
         ) AS loaded) AS extent
         WHERE box IS NOT NULL"
    )
    .select_one_as::<Bounds>()
    .await?;

    Ok(bounds.map_or(COUNTRY, |b| [b.west, b.south, b.east, b.north]))
}

#[derive(db::FromRow)]
struct Bounds {
    west: f64,
    south: f64,
    east: f64,
    north: f64,
}
