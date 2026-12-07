use ladm_domain::{Survey, SurveyMethod};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::parcels::{self, Resurveyed};
use crate::actions::{access, folios, parcel_locks};
use crate::config::sync::sync;
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewSurvey {
    #[validate(required, one_of("sketch", "handheld_gps", "imagery", "precise"))]
    pub survey_method: String,
    #[validate(min_value(0), max_value(1000))]
    pub accuracy_m: Option<f64>,
    #[validate(required, max_length(200000))]
    pub boundary_wkt: String,
    #[validate(required, max_length(500))]
    pub reason: String,
}

/// A parcel's current geometry and every earlier version (B3.3).
pub async fn show(user: Authenticated<User>, Params(parcel): Params<String>) -> laravel::Result<Page> {
    if !access::reads_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let Some(current) = parcels::current(&parcel).await? else {
        return Err(laravel::abort(404));
    };
    let can_register = access::registers(&user).await?;

    Ok(inertia::render(
        "Parcels/Show",
        props! {
            "parcel" => current,
            "versions" => parcels::versions(&parcel).await?,
            "canSurvey" => access::surveys(&user).await?,
            "folioId" => folios::for_parcel(&parcel).await?,
            "canRegister" => can_register,
            "lockHeld" => can_register && parcel_locks::is_held_by(&parcel, &sync().office_id).await?,
        },
    ))
}

/// A surveyor replaces the boundary with a better survey; the old one stays as a version (US-SUR-02).
pub async fn survey(
    user: Authenticated<User>,
    Params(parcel): Params<String>,
    input: ValidRequest<NewSurvey>,
) -> laravel::Result<Redirect> {
    if !access::surveys(&user).await? {
        return Err(laravel::abort(403));
    }
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));
    let Some(method) = SurveyMethod::parse(&input.survey_method) else {
        invalid!(survey_method => "Choose a survey method.");
    };

    let survey = Survey {
        survey_id: laravel::str::uuid().to_string(),
        parcel_id: parcel,
        survey_method: method,
        boundary_wkt: input.boundary_wkt.trim().to_string(),
        surveyor_ref: format!("user:{}", user.id),
        accuracy_m: input.accuracy_m,
        reason: input.reason.trim().to_string(),
    };

    match parcels::resurvey(&actor, survey).await? {
        Resurveyed::Upgraded { .. } => Ok(Redirect::back()),
        Resurveyed::Refused(reason) if reason.contains("boundary") => invalid!(boundary_wkt => reason),
        Resurveyed::Refused(reason) if reason.contains("method") => invalid!(survey_method => reason),
        Resurveyed::Refused(reason) => invalid!(reason => reason),
    }
}
