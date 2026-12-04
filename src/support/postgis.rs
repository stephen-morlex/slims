//! The thin PostGIS layer: the framework has no spatial types, so these queries are plain SQL.
//! PostGIS is installed in the `postgis` schema, so every spatial function and type is schema-qualified.

use laravel::db;

#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct Overlap {
    pub parcel_id: String,
    pub overlap_m2: f64,
}

/// The boundary's true area in square metres, or `None` when the WKT is not a valid polygon.
pub async fn area_m2(boundary_wkt: &str) -> laravel::Result<Option<f64>> {
    // A savepoint keeps a parse error from aborting the caller's transaction...
    let checked = db::transaction(async |tx| {
        db::query!(
            tx,
            "SELECT CASE WHEN postgis.ST_IsValid(g) AND postgis.GeometryType(g) = 'POLYGON'
                THEN postgis.ST_Area(g::postgis.geography) END AS area
             FROM (SELECT postgis.ST_GeomFromText({boundary_wkt}, 4326) AS g) AS candidate"
        )
        .scalar::<Option<f64>>()
        .await
    })
    .await;

    match checked {
        Ok(area) => Ok(area.flatten()),
        Err(_) => Ok(None),
    }
}

/// Live parcels whose boundaries intersect the given one, with the shared area in square metres.
pub async fn overlaps(boundary_wkt: &str, except_parcel_id: &str) -> laravel::Result<Vec<Overlap>> {
    db::query!(
        "SELECT id::text AS parcel_id,
                postgis.ST_Area(postgis.ST_Intersection(boundary, candidate.g)::postgis.geography) AS overlap_m2
         FROM parcels, (SELECT postgis.ST_GeomFromText({boundary_wkt}, 4326) AS g) AS candidate
         WHERE postgis.ST_Intersects(boundary, candidate.g) AND id <> CAST({except_parcel_id} AS uuid)
         ORDER BY overlap_m2 DESC"
    )
    .select_as::<Overlap>()
    .await
}
