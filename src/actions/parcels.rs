use ladm_domain::{Parcel, Survey, SurveyMethod};
use laravel::db;
use serde::Serialize;

use crate::actions::admin_units::{self, Assignment};
use crate::actions::audit::{self, Change};
use crate::actions::{protected_layers, rule_sets};
use crate::support::actor::Actor;
use crate::support::postgis::{self, Overlap};

#[derive(Debug, Clone, PartialEq)]
pub enum Recorded {
    Clear,
    /// Saved, but flagged with a conflict case for the county surveyor instead of silently overlapping.
    InConflict(Vec<Overlap>),
    /// Saved, but held for the Payam Land Council: it takes in a stock route, water point or grazing area.
    Escalated(Vec<protected_layers::Hit>),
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
    let protected = protected_layers::overlaps(&parcel.boundary_wkt).await?;
    if let Some(refusal) = protected_layers::refusal(&protected) {
        return Ok(Recorded::Rejected(refusal));
    }

    let status = if conflicts.is_empty() && protected.is_empty() {
        "recorded"
    } else {
        "in_conflict"
    };
    let (parcel_id, wkt) = (&parcel.parcel_id, &parcel.boundary_wkt);
    let (land_class, survey_method) = (parcel.land_class.as_str(), parcel.survey_method.as_str());
    let accuracy_m = parcel.accuracy_m;
    if accuracy_m.is_some_and(|accuracy| !accuracy.is_finite() || accuracy < 0.0) {
        return Ok(Recorded::Rejected("the accuracy must be a positive number of metres"));
    }

    let assignment = admin_units::assign(wkt).await?;
    let place = Place::from_geometry(&parcel.county, &parcel.payam, None, assignment.as_ref());
    let (county, payam, boma, unit_path) = (&place.county, &place.payam, &place.boma, &place.unit_path);

    let inserted = db::query!(
        "INSERT INTO parcels (id, land_class, survey_method, county, payam, boma, admin_unit_path, boundary,
                              area_m2, status, origin_device_id, accuracy_m)
         VALUES (CAST({parcel_id} AS uuid), {land_class}, {survey_method}, {county}, {payam}, {boma}, {unit_path},
                 postgis.ST_GeomFromText({wkt}, 4326), {area_m2}, {status}, {origin_device_id}, {accuracy_m})
         ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await?;

    if inserted.rows_affected() == 0 {
        return Ok(Recorded::Rejected("the parcel is already recorded"));
    }

    db::query!(
        "INSERT INTO parcel_versions (parcel_id, version, boundary, area_m2, survey_method, accuracy_m, reason,
                                      origin_device_id)
         VALUES (CAST({parcel_id} AS uuid), 1, postgis.ST_GeomFromText({wkt}, 4326), {area_m2}, {survey_method},
                 {accuracy_m}, 'first registration', {origin_device_id})"
    )
    .insert()
    .await?;

    open_conflicts(parcel_id, &conflicts).await?;
    note_placement(parcel_id, (&parcel.county, &parcel.payam), &place, assignment.as_ref()).await?;
    protected_layers::escalate(parcel_id, &protected).await?;

    if !conflicts.is_empty() {
        Ok(Recorded::InConflict(conflicts))
    } else if !protected.is_empty() {
        Ok(Recorded::Escalated(protected))
    } else {
        Ok(Recorded::Clear)
    }
}

async fn open_conflicts(parcel_id: &str, conflicts: &[Overlap]) -> laravel::Result<()> {
    for conflict in conflicts {
        let (other, overlap_m2) = (&conflict.parcel_id, conflict.overlap_m2);

        db::query!(
            "INSERT INTO spatial_conflicts (parcel_id, overlapping_parcel_id, overlap_m2)
             SELECT CAST({parcel_id} AS uuid), CAST({other} AS uuid), {overlap_m2}
             WHERE NOT EXISTS (
                 SELECT 1 FROM spatial_conflicts
                 WHERE status = 'open'
                   AND ((parcel_id = CAST({parcel_id} AS uuid) AND overlapping_parcel_id = CAST({other} AS uuid))
                     OR (parcel_id = CAST({other} AS uuid) AND overlapping_parcel_id = CAST({parcel_id} AS uuid)))
             )"
        )
        .insert()
        .await?;
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum Upgraded {
    /// The parcel now has this version; overlaps it newly has opened conflict cases.
    Upgraded {
        version: i32,
        conflicts: Vec<Overlap>,
    },
    /// This survey was applied before (the same survey ID); nothing changed.
    AlreadyApplied,
    Rejected(&'static str),
}

/// Replaces a parcel's boundary with a new survey's, keeping every earlier version (B3.3, BR-CAD-07).
/// The method must be as good as the current one or better: a sketch never replaces a GPS walk.
pub async fn upgrade_geometry(survey: &Survey, origin_device_id: Option<&str>) -> laravel::Result<Upgraded> {
    if laravel::str::Uuid::parse_str(&survey.survey_id).is_err() {
        return Ok(Upgraded::Rejected("the survey ID is not a UUID"));
    }
    if laravel::str::Uuid::parse_str(&survey.parcel_id).is_err() {
        return Ok(Upgraded::Rejected("the parcel ID is not a UUID"));
    }
    if survey.reason.trim().is_empty() {
        return Ok(Upgraded::Rejected("a geometry change needs a reason"));
    }
    if survey
        .accuracy_m
        .is_some_and(|accuracy| !accuracy.is_finite() || accuracy < 0.0)
    {
        return Ok(Upgraded::Rejected("the accuracy must be a positive number of metres"));
    }

    let survey_id = &survey.survey_id;
    let applied = db::query!("SELECT 1 AS one FROM parcel_versions WHERE survey_id = CAST({survey_id} AS uuid)")
        .select_one_as::<One>()
        .await?;
    if applied.is_some() {
        return Ok(Upgraded::AlreadyApplied);
    }

    let Some(current) = current(&survey.parcel_id).await? else {
        return Ok(Upgraded::Rejected("there is no such parcel"));
    };
    let current_method = SurveyMethod::parse(&current.survey_method).unwrap_or(SurveyMethod::Sketch);
    if survey.survey_method.rank() < current_method.rank() {
        return Ok(Upgraded::Rejected(
            "the new survey method is less accurate than the parcel's current one",
        ));
    }

    let Some(area_m2) = postgis::area_m2(&survey.boundary_wkt).await? else {
        return Ok(Upgraded::Rejected("the boundary is not a valid polygon"));
    };

    let thresholds = rule_sets::current().await?.thresholds();
    let conflicts: Vec<Overlap> = postgis::overlaps(&survey.boundary_wkt, &survey.parcel_id)
        .await?
        .into_iter()
        .filter(|overlap| thresholds.is_overlap_conflict(overlap.overlap_m2))
        .collect();
    let protected = protected_layers::overlaps(&survey.boundary_wkt).await?;
    if let Some(refusal) = protected_layers::refusal(&protected) {
        return Ok(Upgraded::Rejected(refusal));
    }

    let assignment = admin_units::assign(&survey.boundary_wkt).await?;
    let place = Place::from_geometry(
        &current.county,
        &current.payam,
        current.boma.as_deref(),
        assignment.as_ref(),
    );
    let (county, payam, boma, unit_path) = (&place.county, &place.payam, &place.boma, &place.unit_path);

    let parcel_id = &survey.parcel_id;
    let version = current.version + 1;
    let (wkt, method, accuracy_m) = (&survey.boundary_wkt, survey.survey_method.as_str(), survey.accuracy_m);
    let (reason, surveyor_ref) = (survey.reason.trim(), &survey.surveyor_ref);
    let in_conflict = !conflicts.is_empty() || !protected.is_empty();

    db::query!(
        "INSERT INTO parcel_versions (parcel_id, version, boundary, area_m2, survey_method, accuracy_m, reason,
                                      survey_id, surveyor_ref, origin_device_id)
         VALUES (CAST({parcel_id} AS uuid), {version}, postgis.ST_GeomFromText({wkt}, 4326), {area_m2}, {method},
                 {accuracy_m}, {reason}, CAST({survey_id} AS uuid), {surveyor_ref}, {origin_device_id})"
    )
    .insert()
    .await?;
    db::query!(
        "UPDATE parcels
         SET boundary = postgis.ST_GeomFromText({wkt}, 4326), area_m2 = {area_m2}, survey_method = {method},
             accuracy_m = {accuracy_m}, version = {version}, updated_at = now(),
             county = {county}, payam = {payam}, boma = {boma}, admin_unit_path = {unit_path},
             status = CASE WHEN {in_conflict} THEN 'in_conflict' ELSE status END
         WHERE id = CAST({parcel_id} AS uuid)"
    )
    .update()
    .await?;

    open_conflicts(parcel_id, &conflicts).await?;
    note_placement(
        parcel_id,
        (&current.county, &current.payam),
        &place,
        assignment.as_ref(),
    )
    .await?;
    protected_layers::escalate(parcel_id, &protected).await?;

    Ok(Upgraded::Upgraded { version, conflicts })
}

/// The county, payam and boma a parcel is filed under: from its geometry when unit boundaries cover it,
/// otherwise as the field team (or the current record) gave them.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    county: String,
    payam: String,
    boma: Option<String>,
    unit_path: Option<String>,
}

impl Place {
    fn from_geometry(county: &str, payam: &str, boma: Option<&str>, assignment: Option<&Assignment>) -> Self {
        let name = |placed: Option<&admin_units::Placed>, given: &str| {
            placed.map_or_else(|| given.to_string(), |placed| placed.name.clone())
        };
        let Some(assignment) = assignment else {
            return Self {
                county: county.to_string(),
                payam: payam.to_string(),
                boma: boma.map(String::from),
                unit_path: None,
            };
        };

        Self {
            county: name(assignment.county.as_ref(), county),
            payam: name(assignment.payam.as_ref(), payam),
            boma: assignment
                .boma
                .as_ref()
                .map(|placed| placed.name.clone())
                .or_else(|| boma.map(String::from)),
            unit_path: assignment.unit_path().map(String::from),
        }
    }
}

/// Audits where the geometry overrode the county or payam given, and any unit border the parcel crosses.
async fn note_placement(
    parcel_id: &str,
    (given_county, given_payam): (&str, &str),
    place: &Place,
    assignment: Option<&Assignment>,
) -> laravel::Result<()> {
    let Some(assignment) = assignment else {
        return Ok(());
    };
    let differs = |given: &str, placed: &str| !given.trim().eq_ignore_ascii_case(placed.trim());

    if differs(given_county, &place.county) || differs(given_payam, &place.payam) {
        let before = serde_json::json!({ "county": given_county, "payam": given_payam });
        let after = serde_json::json!({ "county": place.county, "payam": place.payam, "boma": place.boma });
        audit::record(
            &Actor::system(),
            Change {
                entity_type: "parcel",
                entity_id: parcel_id,
                action: "admin_units_from_geometry",
                before: Some(&before),
                after: Some(&after),
                reason: Some("the county or payam given disagreed with where the boundary lies"),
            },
        )
        .await?;
    }

    if !assignment.straddles.is_empty() {
        let after = serde_json::json!({ "straddles": assignment.straddles });
        audit::record(
            &Actor::system(),
            Change {
                entity_type: "parcel",
                entity_id: parcel_id,
                action: "straddles_admin_units",
                before: None,
                after: Some(&after),
                reason: Some("the boundary crosses a unit border; it is filed under the unit holding most of it"),
            },
        )
        .await?;
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq, db::FromRow)]
struct One {
    one: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Current {
    pub id: String,
    pub land_class: String,
    pub county: String,
    pub payam: String,
    pub boma: Option<String>,
    pub admin_unit_path: Option<String>,
    pub status: String,
    pub version: i32,
    pub survey_method: String,
    pub accuracy_m: Option<f64>,
    pub area_m2: f64,
}

pub async fn current(parcel_id: &str) -> laravel::Result<Option<Current>> {
    if laravel::str::Uuid::parse_str(parcel_id).is_err() {
        return Ok(None);
    }

    db::query!(
        "SELECT id::text AS id, land_class, county, payam, boma, admin_unit_path, status, version, survey_method,
                accuracy_m, area_m2
         FROM parcels WHERE id = CAST({parcel_id} AS uuid)"
    )
    .select_one_as()
    .await
}

/// One version of a parcel's geometry, newest first in [`versions`].
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Version {
    pub version: i32,
    pub survey_method: String,
    pub accuracy_m: Option<f64>,
    pub area_m2: f64,
    pub reason: String,
    pub surveyor_ref: Option<String>,
    pub boundary_wkt: String,
    pub created_at: String,
}

pub async fn versions(parcel_id: &str) -> laravel::Result<Vec<Version>> {
    db::query!(
        "SELECT version, survey_method, accuracy_m, area_m2, reason, surveyor_ref,
                postgis.ST_AsText(boundary) AS boundary_wkt,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM parcel_versions WHERE parcel_id = CAST({parcel_id} AS uuid)
         ORDER BY version DESC"
    )
    .select_as()
    .await
}

/// What became of a survey an officer entered at this tier.
#[derive(Debug, Clone, PartialEq)]
pub enum Resurveyed {
    Upgraded { version: i32, in_conflict: bool },
    Refused(String),
}

/// A surveyor's new boundary for a parcel, recorded at this tier and sealed for the tiers above,
/// with the geometry before and after in the audit log (US-SUR-02).
pub async fn resurvey(actor: &crate::support::actor::Actor, survey: Survey) -> laravel::Result<Resurveyed> {
    let Some(before) = current(&survey.parcel_id).await? else {
        return Ok(Resurveyed::Refused("there is no such parcel".into()));
    };
    let parcel_id = survey.parcel_id.clone();
    let reason = survey.reason.clone();

    let (_, refusal) = crate::actions::sync::record_locally(ladm_domain::LandEvent::SurveyRecorded(survey)).await?;
    let after = current(&parcel_id).await?.unwrap_or_else(|| before.clone());
    if after.version == before.version {
        return Ok(Resurveyed::Refused(
            refusal.unwrap_or_else(|| "the survey was not applied".into()),
        ));
    }

    let (before_json, after_json) = (serde_json::to_value(&before)?, serde_json::to_value(&after)?);
    crate::actions::audit::record(
        actor,
        crate::actions::audit::Change {
            entity_type: "parcel",
            entity_id: &parcel_id,
            action: "resurveyed",
            before: Some(&before_json),
            after: Some(&after_json),
            reason: Some(&reason),
        },
    )
    .await?;

    Ok(Resurveyed::Upgraded {
        version: after.version,
        in_conflict: after.status == "in_conflict",
    })
}
