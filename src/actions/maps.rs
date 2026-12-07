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

/// Parcels whose ID starts with the text, or whose county, payam or boma (in English or Arabic) contains it.
pub async fn search_parcels(text: &str) -> laravel::Result<Vec<ParcelHit>> {
    let escaped = text
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let (prefix, contains) = (format!("{escaped}%"), format!("%{escaped}%"));

    db::query!(
        "SELECT parcel.id::text AS id, parcel.land_class, parcel.status, parcel.county, parcel.payam, parcel.boma,
                parcel.area_m2, postgis.ST_XMin(parcel.boundary) AS west, postgis.ST_YMin(parcel.boundary) AS south,
                postgis.ST_XMax(parcel.boundary) AS east, postgis.ST_YMax(parcel.boundary) AS north
         FROM parcels AS parcel
         WHERE parcel.id::text ILIKE {prefix}
            OR parcel.county ILIKE {contains} OR parcel.payam ILIKE {contains} OR parcel.boma ILIKE {contains}
            OR EXISTS (
                SELECT 1 FROM admin_units AS unit
                WHERE (parcel.admin_unit_path = unit.path OR parcel.admin_unit_path LIKE unit.path || '.%')
                  AND (unit.name ILIKE {contains} OR unit.name_ar ILIKE {contains})
            )
         ORDER BY parcel.id::text ILIKE {prefix} DESC, parcel.county, parcel.payam, parcel.id
         LIMIT 20"
    )
    .select_as()
    .await
}

pub async fn find_parcel(parcel_id: &str) -> laravel::Result<Option<ParcelHit>> {
    if laravel::str::Uuid::parse_str(parcel_id).is_err() {
        return Ok(None);
    }

    db::query!(
        "SELECT id::text AS id, land_class, status, county, payam, boma, area_m2,
                postgis.ST_XMin(boundary) AS west, postgis.ST_YMin(boundary) AS south,
                postgis.ST_XMax(boundary) AS east, postgis.ST_YMax(boundary) AS north
         FROM parcels WHERE id = CAST({parcel_id} AS uuid)"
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
