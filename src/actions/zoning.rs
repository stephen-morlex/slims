//! Zoning layers and land-use plans with effective dates (B3.6): the State adopts a plan of zones
//! for its territory (BR-PRM-01), and every application is checked against the plan in force on
//! its date (BR-PRM-02, BR-ALC-07). A later plan for the same State replaces the earlier one from
//! its effective date; earlier plans stay on record for applications dated before it.

use ladm_domain::{LAND_USES, LandEvent, Zone, ZoningPlanAdoption};
use laravel::db;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::actions::decisions::{self, Proposed};
use crate::actions::{downstream, rule_sets};
use crate::models::User;
use crate::support::actor::Actor;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Plan {
    pub id: String,
    pub name: String,
    pub jurisdiction_path: String,
    pub status: String,
    pub effective_from: String,
    pub gazette_ref: String,
    pub decision_id: Option<String>,
    pub zone_count: i64,
    pub in_force: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct ZoneRow {
    pub id: i64,
    pub land_use: String,
    pub label: String,
    pub area_m2: f64,
    pub boundary_wkt: String,
}

/// A zone in force over part of a parcel on a given date.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Zoning {
    pub plan_id: String,
    pub plan_name: String,
    pub effective_from: String,
    pub land_use: String,
    pub label: String,
    pub overlap_m2: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Proposal {
    Proposed { plan_id: String, decision_id: String },
    Refused(String),
}

pub struct NewPlan<'a> {
    pub name: &'a str,
    pub jurisdiction_path: &'a str,
    pub effective_from: Date,
    pub gazette_ref: &'a str,
    pub zones: &'a [Zone],
}

pub async fn all() -> laravel::Result<Vec<Plan>> {
    let today = laravel::time::today().to_string();

    db::query!(
        "WITH in_force AS (
             SELECT DISTINCT ON (jurisdiction_path) id FROM zoning_plans
             WHERE status = 'adopted' AND effective_from <= CAST({today} AS date)
             ORDER BY jurisdiction_path, effective_from DESC
         )
         SELECT p.id::text AS id, p.name, p.jurisdiction_path, p.status, p.gazette_ref,
                p.decision_id::text AS decision_id, to_char(p.effective_from, 'YYYY-MM-DD') AS effective_from,
                (SELECT count(*) FROM zones WHERE plan_id = p.id) AS zone_count,
                EXISTS (SELECT 1 FROM in_force WHERE in_force.id = p.id) AS in_force
         FROM zoning_plans p
         ORDER BY p.jurisdiction_path, p.effective_from DESC, p.created_at DESC"
    )
    .select_as()
    .await
}

pub async fn find(plan_id: &str) -> laravel::Result<Option<Plan>> {
    if laravel::str::Uuid::parse_str(plan_id).is_err() {
        return Ok(None);
    }

    Ok(all().await?.into_iter().find(|plan| plan.id == plan_id))
}

pub async fn zones(plan_id: &str) -> laravel::Result<Vec<ZoneRow>> {
    db::query!(
        "SELECT id, land_use, label, area_m2, postgis.ST_AsText(boundary) AS boundary_wkt
         FROM zones WHERE plan_id = CAST({plan_id} AS uuid) ORDER BY label, id"
    )
    .select_as()
    .await
}

/// The zones covering a parcel under the plans in force on a date, largest share first.
pub async fn for_parcel(parcel_id: &str, on: Date) -> laravel::Result<Vec<Zoning>> {
    if laravel::str::Uuid::parse_str(parcel_id).is_err() {
        return Ok(Vec::new());
    }
    let on = on.to_string();

    db::query!(
        "WITH in_force AS (
             SELECT DISTINCT ON (jurisdiction_path) id FROM zoning_plans
             WHERE status = 'adopted' AND effective_from <= CAST({on} AS date)
             ORDER BY jurisdiction_path, effective_from DESC
         )
         SELECT p.id::text AS plan_id, p.name AS plan_name, to_char(p.effective_from, 'YYYY-MM-DD') AS effective_from,
                z.land_use, z.label,
                postgis.ST_Area(postgis.ST_Intersection(z.boundary, parcel.boundary)::postgis.geography) AS overlap_m2
         FROM in_force
         JOIN zoning_plans p ON p.id = in_force.id
         JOIN zones z ON z.plan_id = p.id
         JOIN parcels parcel ON parcel.id = CAST({parcel_id} AS uuid)
         WHERE postgis.ST_Intersects(z.boundary, parcel.boundary)
         ORDER BY overlap_m2 DESC"
    )
    .select_as()
    .await
}

/// A State Ministry approver proposes a plan; a second approver adopts it (US-SMA-03, BR-GEN-03).
pub async fn propose(proposer: &User, actor: &Actor, plan: NewPlan<'_>) -> laravel::Result<Proposal> {
    if let Some(refusal) = refusal(&plan).await? {
        return Ok(Proposal::Refused(refusal));
    }

    let mut areas = Vec::with_capacity(plan.zones.len());
    for zone in plan.zones {
        match area_m2(&zone.boundary_wkt).await? {
            Some(area) => areas.push(area),
            None => {
                return Ok(Proposal::Refused(format!(
                    "the boundary of zone `{}` is not a valid polygon",
                    zone.label
                )));
            }
        }
    }
    if let Some(refusal) = overlapping_zones(plan.zones).await? {
        return Ok(Proposal::Refused(refusal));
    }

    db::transaction(async |_| {
        let plan_id = laravel::str::uuid().to_string();
        let subject = format!("zoning_plan:{plan_id}");
        let reasons = format!("Adopt land-use plan `{}` under {}", plan.name, plan.gazette_ref);
        let decision_id = match decisions::propose(
            proposer,
            actor,
            decisions::ADOPT_ZONING_PLAN,
            &subject,
            Some(plan.jurisdiction_path),
            &reasons,
        )
        .await?
        {
            Proposed::Opened(decision_id) => decision_id,
            Proposed::Refused(reason) => return Ok(Proposal::Refused(reason)),
        };

        let (name, jurisdiction, gazette_ref) = (plan.name, plan.jurisdiction_path, plan.gazette_ref);
        let (effective_from, now) = (plan.effective_from.to_string(), laravel::now().timestamp());
        db::query!(
            "INSERT INTO zoning_plans (id, name, jurisdiction_path, status, effective_from, gazette_ref, decision_id,
                                       created_at)
             VALUES (CAST({plan_id} AS uuid), {name}, {jurisdiction}, 'proposed', CAST({effective_from} AS date),
                     {gazette_ref}, CAST({decision_id} AS uuid), {now})"
        )
        .insert()
        .await?;
        for (zone, area) in plan.zones.iter().zip(&areas) {
            insert_zone(&plan_id, zone, *area).await?;
        }

        let after = serde_json::json!({
            "name": name,
            "jurisdiction": jurisdiction,
            "effective_from": effective_from,
            "gazette_ref": gazette_ref,
            "zones": plan.zones.len(),
        });
        audit::record(
            actor,
            Change {
                entity_type: "zoning_plan",
                entity_id: &plan_id,
                action: "proposed",
                before: None,
                after: Some(&after),
                reason: Some(&reasons),
            },
        )
        .await?;

        Ok(Proposal::Proposed { plan_id, decision_id })
    })
    .await
}

pub(crate) enum Settled {
    Adopted,
    Rejected,
    Refused(String),
}

/// Applies an approved or rejected adoption decision to its plan, and pushes an adopted plan down.
pub(crate) async fn settle(plan_id: &str, approved: bool) -> laravel::Result<Settled> {
    if !approved {
        db::query!(
            "UPDATE zoning_plans SET status = 'rejected' WHERE id = CAST({plan_id} AS uuid) AND status = 'proposed'"
        )
        .update()
        .await?;

        return Ok(Settled::Rejected);
    }

    let today = laravel::time::today().to_string();
    let starts_today_or_later = db::query!(
        "SELECT effective_from >= CAST({today} AS date) FROM zoning_plans WHERE id = CAST({plan_id} AS uuid)"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false);
    if !starts_today_or_later {
        return Ok(Settled::Refused("a zoning plan cannot take effect in the past".into()));
    }

    let adopted = db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE zoning_plans SET status = 'adopted' WHERE id = CAST({plan_id} AS uuid) AND status = 'proposed'"
        )
        .update()
        .await
    })
    .await;
    match adopted {
        Ok(_) => {}
        Err(error) if db::is_unique_violation(&error) => {
            return Ok(Settled::Refused(
                "another plan for this State already takes effect on that day".into(),
            ));
        }
        Err(error) => return Err(error),
    }

    downstream::publish(LandEvent::ZoningPlanAdopted(adoption(plan_id).await?)).await?;

    Ok(Settled::Adopted)
}

/// Records a plan the tier above adopted, so this office checks applications against it too.
pub(crate) async fn apply_adoption(plan: &ZoningPlanAdoption) -> laravel::Result<()> {
    let (plan_id, name, jurisdiction) = (&plan.plan_id, &plan.name, &plan.jurisdiction_path);
    let (effective_from, gazette_ref, now) = (&plan.effective_from, &plan.gazette_ref, laravel::now().timestamp());

    let inserted = db::query!(
        "INSERT INTO zoning_plans (id, name, jurisdiction_path, status, effective_from, gazette_ref,
                                   received_from_upstream, created_at)
         VALUES (CAST({plan_id} AS uuid), {name}, {jurisdiction}, 'adopted', CAST({effective_from} AS date),
                 {gazette_ref}, true, {now})
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;
    if inserted.rows_affected() == 0 {
        return Ok(());
    }

    for zone in &plan.zones {
        let Some(area) = area_m2(&zone.boundary_wkt).await? else {
            continue;
        };
        insert_zone(plan_id, zone, area).await?;
    }

    Ok(())
}

async fn refusal(plan: &NewPlan<'_>) -> laravel::Result<Option<String>> {
    if crate::config::sync::sync().upstream().is_some() {
        return Ok(Some(
            "zoning plans are adopted at the state hub and reach this office by sync".into(),
        ));
    }
    if plan.effective_from < laravel::time::today() {
        return Ok(Some("a zoning plan cannot take effect in the past".into()));
    }
    if plan.zones.is_empty() {
        return Ok(Some("a zoning plan needs at least one zone".into()));
    }
    if let Some(zone) = plan
        .zones
        .iter()
        .find(|zone| !LAND_USES.contains(&zone.land_use.as_str()))
    {
        return Ok(Some(format!("`{}` is not a land use", zone.land_use)));
    }

    let path = plan.jurisdiction_path;
    let level = db::query!("SELECT level FROM admin_units WHERE path = {path}")
        .scalar::<String>()
        .await?;

    Ok(match level.as_deref() {
        None => Some("there is no such administrative unit".into()),
        Some("state") => None,
        Some(_) => Some("the State zones land, so a plan covers a whole State".into()),
    })
}

/// Zones of one plan may not overlap beyond the tolerance, or a place would have two zonings.
async fn overlapping_zones(zones: &[Zone]) -> laravel::Result<Option<String>> {
    let thresholds = rule_sets::current().await?.thresholds();

    for (index, first) in zones.iter().enumerate() {
        for second in &zones[index + 1..] {
            let (a, b) = (&first.boundary_wkt, &second.boundary_wkt);
            let shared = db::query!(
                "SELECT postgis.ST_Area(postgis.ST_Intersection(postgis.ST_GeomFromText({a}, 4326),
                                                                postgis.ST_GeomFromText({b}, 4326))::postgis.geography)"
            )
            .scalar::<f64>()
            .await?
            .unwrap_or(0.0);

            if thresholds.is_overlap_conflict(shared) {
                return Ok(Some(format!(
                    "zones `{}` and `{}` overlap by {shared:.0} m²",
                    first.label, second.label
                )));
            }
        }
    }

    Ok(None)
}

/// The zone's true area in square metres, or `None` unless the WKT is a valid polygon or multipolygon.
async fn area_m2(boundary_wkt: &str) -> laravel::Result<Option<f64>> {
    let checked = db::transaction(async |tx| {
        db::query!(
            tx,
            "SELECT CASE WHEN postgis.ST_IsValid(g) AND postgis.GeometryType(g) IN ('POLYGON', 'MULTIPOLYGON')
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

async fn insert_zone(plan_id: &str, zone: &Zone, area_m2: f64) -> laravel::Result<()> {
    let (land_use, label, wkt) = (&zone.land_use, &zone.label, &zone.boundary_wkt);

    db::query!(
        "INSERT INTO zones (plan_id, land_use, label, boundary, area_m2)
         VALUES (CAST({plan_id} AS uuid), {land_use}, {label},
                 postgis.ST_Multi(postgis.ST_GeomFromText({wkt}, 4326)), {area_m2})"
    )
    .insert()
    .await?;

    Ok(())
}

async fn adoption(plan_id: &str) -> laravel::Result<ZoningPlanAdoption> {
    let plan = find(plan_id)
        .await?
        .ok_or_else(|| laravel::Error::msg("the zoning plan exists"))?;
    let zones = zones(plan_id)
        .await?
        .into_iter()
        .map(|zone| Zone {
            land_use: zone.land_use,
            label: zone.label,
            boundary_wkt: zone.boundary_wkt,
        })
        .collect();

    Ok(ZoningPlanAdoption {
        plan_id: plan.id,
        name: plan.name,
        jurisdiction_path: plan.jurisdiction_path,
        effective_from: plan.effective_from,
        gazette_ref: plan.gazette_ref,
        zones,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct State {
    pub path: String,
    pub name: String,
}

/// The States a plan may cover.
pub async fn states() -> laravel::Result<Vec<State>> {
    db::query!("SELECT path, name FROM admin_units WHERE level = 'state' ORDER BY name")
        .select_as()
        .await
}
