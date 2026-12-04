use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde::Deserialize;
use serde_json::json;

use crate::actions::access;
use crate::actions::parcel_locks::{self, Acquired};
use crate::config::sync::sync;
use crate::models::User;
use crate::support::actor::Actor;
use crate::support::signed_request;

/// Minutes before expiry at which the lock screen warns the officer.
pub const EXPIRY_WARNING_MINUTES: i64 = 10;

#[laravel::input]
#[validate(authenticated)]
pub struct LockRequest {
    #[validate(required, uuid)]
    pub parcel_id: String,
    #[validate(required, max_length(100))]
    pub case_ref: String,
}

/// The locks this office holds, soonest to expire first (B2.12).
pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    if !access::requests_locks(&user).await? {
        return Err(laravel::abort(403));
    }
    let sync = sync();
    let issues_locks = sync.issues_locks();

    Ok(inertia::render(
        "Locks/Index",
        props! {
            "locks" => parcel_locks::held_by(&sync.office_id).await?,
            "officeId" => sync.office_id,
            "issuesLocks" => issues_locks,
            "warningMinutes" => EXPIRY_WARNING_MINUTES,
        },
    ))
}

/// An officer asks for a parcel's lock against a case; a county relay asks the state hub.
pub async fn store(user: Authenticated<User>, input: ValidRequest<LockRequest>) -> laravel::Result<Redirect> {
    if !access::requests_locks(&user).await? {
        return Err(laravel::abort(403));
    }
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));
    let office_id = sync().office_id;

    match parcel_locks::acquire(&actor, &input.parcel_id, &office_id, &input.case_ref).await? {
        Acquired::Granted(_) => Ok(Redirect::back()),
        Acquired::HeldBy(lock) => invalid!(parcel_id => format!(
            "The {} office holds this parcel for case {} until {}.",
            lock.office_id, lock.case_ref, lock.expires_at
        )),
        Acquired::UnknownParcel => invalid!(parcel_id => "There is no recorded parcel with this ID."),
        Acquired::Unavailable(reason) => invalid!(parcel_id => format!("No lock was issued: {reason}.")),
    }
}

pub async fn destroy(
    user: Authenticated<User>,
    Params(lock_id): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    if !access::requests_locks(&user).await? {
        return Err(laravel::abort(403));
    }
    let actor = Actor::user(&user, Some(request.ip().to_string()));

    if parcel_locks::find_held(&lock_id, &sync().office_id).await?.is_none() {
        return Err(laravel::abort(404));
    }
    parcel_locks::release(&actor, &lock_id).await?;

    Ok(Redirect::back())
}

#[derive(Deserialize)]
struct ApiLockRequest {
    parcel_id: String,
    case_ref: String,
}

/// A county relay asks this state hub for a lock, signed with the relay's key.
pub async fn api_store(request: Request) -> laravel::Result<Response> {
    let body = request.content().map(|bytes| bytes.to_vec()).unwrap_or_default();
    let Some(relay) = signed_request::caller(&request, &body)
        .await?
        .filter(|device| device.is_relay())
    else {
        return Err(laravel::abort(401));
    };
    if !sync().issues_locks() {
        return Ok(Json(json!({ "message": "Only the state hub issues parcel locks." }))
            .with_status(StatusCode::MISDIRECTED_REQUEST));
    }

    let Ok(lock_request) = serde_json::from_slice::<ApiLockRequest>(&body) else {
        return Ok(
            Json(json!({ "message": "The body must name a parcel_id and a case_ref." }))
                .with_status(StatusCode::UNPROCESSABLE_ENTITY),
        );
    };
    if lock_request.case_ref.trim().is_empty() || lock_request.case_ref.len() > 100 {
        return Ok(Json(json!({ "message": "The case_ref must be 1 to 100 characters." }))
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }

    let actor = Actor {
        ip_address: Some(request.ip().to_string()),
        ..Actor::device(&relay.id, &relay.office_id)
    };

    let response = match parcel_locks::acquire(
        &actor,
        &lock_request.parcel_id,
        &relay.office_id,
        &lock_request.case_ref,
    )
    .await?
    {
        Acquired::Granted(lock) => Json(lock).with_status(StatusCode::CREATED),
        Acquired::HeldBy(lock) => Json(json!({ "message": "Another office holds this parcel.", "lock": lock }))
            .with_status(StatusCode::CONFLICT),
        Acquired::UnknownParcel => return Err(laravel::abort(404)),
        Acquired::Unavailable(reason) => {
            Json(json!({ "message": reason })).with_status(StatusCode::SERVICE_UNAVAILABLE)
        }
    };

    Ok(response)
}

/// A county relay gives back a lock its office holds.
pub async fn api_destroy(Params(lock_id): Params<String>, request: Request) -> laravel::Result<StatusCode> {
    let Some(relay) = signed_request::caller(&request, b"")
        .await?
        .filter(|device| device.is_relay())
    else {
        return Err(laravel::abort(401));
    };
    let actor = Actor {
        ip_address: Some(request.ip().to_string()),
        ..Actor::device(&relay.id, &relay.office_id)
    };

    if parcel_locks::find_held(&lock_id, &relay.office_id).await?.is_none()
        || !parcel_locks::release(&actor, &lock_id).await?
    {
        return Err(laravel::abort(404));
    }

    Ok(StatusCode::NO_CONTENT)
}
