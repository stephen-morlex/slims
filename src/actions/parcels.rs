use ladm_domain::Parcel;
use laravel::db;

use crate::actions::rule_sets;
use crate::support::postgis::{self, Overlap};

#[derive(Debug, Clone, PartialEq)]
pub enum Recorded {
    Clear,
    /// Saved, but flagged with a conflict case for the county surveyor instead of silently overlapping.
    InConflict(Vec<Overlap>),
    Rejected(&'static str),
}

/// Records a parcel, opening a conflict case for every live parcel it overlaps beyond the tolerance.
pub async fn record(parcel: &Parcel, origin_device_id: Option<&str>) -> laravel::Result<Recorded> {
    if laravel::str::Uuid::parse_str(&parcel.parcel_id).is_err() {
        return Ok(Recorded::Rejected("the parcel ID is not a UUID"));
    }

    let Some(area_m2) = postgis::area_m2(&parcel.boundary_wkt).await? else {
        return Ok(Recorded::Rejected("the boundary is not a valid polygon"));
    };

    let thresholds = rule_sets::current().await?.thresholds();
    let conflicts: Vec<Overlap> = postgis::overlaps(&parcel.boundary_wkt, &parcel.parcel_id)
        .await?
        .into_iter()
        .filter(|overlap| thresholds.is_overlap_conflict(overlap.overlap_m2))
        .collect();

    let status = if conflicts.is_empty() {
        "recorded"
    } else {
        "in_conflict"
    };
    let (parcel_id, wkt) = (&parcel.parcel_id, &parcel.boundary_wkt);
    let (land_class, survey_method) = (parcel.land_class.as_str(), parcel.survey_method.as_str());
    let (county, payam) = (&parcel.county, &parcel.payam);

    let inserted = db::query!(
        "INSERT INTO parcels (id, land_class, survey_method, county, payam, boundary, area_m2, status, origin_device_id)
         VALUES (CAST({parcel_id} AS uuid), {land_class}, {survey_method}, {county}, {payam},
                 postgis.ST_GeomFromText({wkt}, 4326), {area_m2}, {status}, {origin_device_id})
         ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await?;

    if inserted.rows_affected() == 0 {
        return Ok(Recorded::Rejected("the parcel is already recorded"));
    }

    for conflict in &conflicts {
        let (other, overlap_m2) = (&conflict.parcel_id, conflict.overlap_m2);

        db::query!(
            "INSERT INTO spatial_conflicts (parcel_id, overlapping_parcel_id, overlap_m2)
             VALUES (CAST({parcel_id} AS uuid), CAST({other} AS uuid), {overlap_m2})"
        )
        .insert()
        .await?;
    }

    if conflicts.is_empty() {
        Ok(Recorded::Clear)
    } else {
        Ok(Recorded::InConflict(conflicts))
    }
}
