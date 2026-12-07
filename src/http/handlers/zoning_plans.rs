use ladm_domain::{LAND_USES, Zone};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;

use crate::actions::zoning::{self, NewPlan, Proposal};
use crate::actions::{access, maps};
use crate::models::User;
use crate::support::actor::Actor;

const ZONING_ROLES: [&str; 1] = ["SMA"];

#[laravel::query]
#[derive(Serialize)]
pub struct ZoningCheck {
    #[validate(max_length(36))]
    pub parcel: Option<String>,
    pub on: Option<Date>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StorePlan {
    #[validate(required, max_length(200))]
    pub name: String,
    #[validate(required, max_length(200))]
    pub jurisdiction_path: String,
    #[validate(required)]
    pub effective_from: Date,
    #[validate(required, max_length(200))]
    pub gazette_ref: String,
    #[validate(required, min_items(1), max_items(200))]
    pub zones: Vec<ZoneInput>,
}

#[laravel::input]
pub struct ZoneInput {
    #[validate(
        required,
        one_of(
            "residential",
            "commercial",
            "industrial",
            "mixed_use",
            "agricultural",
            "pastoral",
            "forest",
            "conservation",
            "public_facilities",
            "open_space"
        )
    )]
    pub land_use: String,
    #[validate(required, max_length(120))]
    pub label: String,
    #[validate(required, max_length(200000))]
    pub boundary_wkt: String,
}

/// Every land-use plan, which is in force today, and the zoning of a parcel on a chosen date (BR-PRM-02).
pub async fn index(user: Authenticated<User>, Query(check): Query<ZoningCheck>) -> laravel::Result<Page> {
    let on = check.on.unwrap_or_else(laravel::time::today);
    let zoning = match &check.parcel {
        Some(parcel) => Some(zoning::for_parcel(parcel, on).await?),
        None => None,
    };
    let on_map = match &check.parcel {
        Some(parcel) if access::views_map(&user).await? => maps::find_parcel(parcel).await?,
        _ => None,
    };

    Ok(inertia::render(
        "Zoning/Index",
        props! {
            "plans" => zoning::all().await?,
            "check" => serde_json::json!({ "parcel": check.parcel, "on": on.to_string() }),
            "zoning" => zoning,
            "parcelOnMap" => on_map,
            "imagery" => crate::config::maps::imagery(),
            "parcelsFromZoom" => maps::PARCELS_FROM_ZOOM,
            "maxZoom" => maps::MAX_ZOOM,
            "canPropose" => access::holds(user.id, &ZONING_ROLES, None).await?,
        },
    ))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    if !access::holds(user.id, &ZONING_ROLES, None).await? {
        return Err(laravel::abort(403));
    }

    Ok(inertia::render(
        "Zoning/Create",
        props! {
            "states" => zoning::states().await?,
            "landUses" => LAND_USES,
        },
    ))
}

/// A State Ministry approver proposes a plan; a second approver adopts it (US-SMA-03).
pub async fn store(user: Authenticated<User>, input: ValidRequest<StorePlan>) -> laravel::Result<Redirect> {
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));
    let zones: Vec<Zone> = input
        .zones
        .iter()
        .map(|zone| Zone {
            land_use: zone.land_use.clone(),
            label: zone.label.trim().to_string(),
            boundary_wkt: zone.boundary_wkt.trim().to_string(),
        })
        .collect();
    let plan = NewPlan {
        name: input.name.trim(),
        jurisdiction_path: &input.jurisdiction_path,
        effective_from: input.effective_from,
        gazette_ref: input.gazette_ref.trim(),
        zones: &zones,
    };

    match zoning::propose(&user, &actor, plan).await? {
        Proposal::Proposed { plan_id, .. } => Ok(redirect!(show, plan = plan_id)),
        Proposal::Refused(reason) => invalid!(zones => reason),
    }
}

pub async fn show(user: Authenticated<User>, Params(plan_id): Params<String>) -> laravel::Result<Page> {
    let Some(plan) = zoning::find(&plan_id).await? else {
        return Err(laravel::abort(404));
    };

    Ok(inertia::render(
        "Zoning/Show",
        props! {
            "zones" => zoning::zones(&plan.id).await?,
            "plan" => plan,
            "canDecide" => access::holds(user.id, &ZONING_ROLES, None).await?,
        },
    ))
}
