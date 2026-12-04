use ladm_domain::Enrolment;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::devices::{self, Enrolled, Revoked};
use crate::config::sync::sync;
use crate::models::{User, UserPolicy};
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authorize(UserPolicy::manage_roles))]
pub struct NewDevice {
    #[validate(required, alpha_dash, max_length(100))]
    pub device_id: String,
    #[validate(required, max_length(100))]
    pub office_id: String,
    #[validate(required, one_of("tablet", "relay"))]
    pub kind: String,
    #[validate(required, base64, max_length(60))]
    pub public_key: String,
}

#[laravel::input]
#[validate(authorize(UserPolicy::manage_roles))]
pub struct NewRevocation {
    #[validate(required, max_length(500))]
    pub reason: String,
    #[validate(min_value(0))]
    pub after_sequence: Option<i64>,
}

/// Enrolled tablets and relays, with their last contact (US-ADM-02).
pub async fn index(admin: Authenticated<User>) -> laravel::Result<Page> {
    admin.authorize(UserPolicy::manage_roles, ()).await?;

    Ok(inertia::render(
        "Admin/Devices",
        props! {
            "devices" => devices::all().await?,
            "officeId" => sync().office_id,
        },
    ))
}

pub async fn store(admin: Authenticated<User>, input: ValidRequest<NewDevice>) -> laravel::Result<Redirect> {
    let actor = Actor::user(&admin, Some(input.request().ip().to_string()));
    let enrolment = Enrolment {
        device_id: input.device_id.clone(),
        office_id: input.office_id.clone(),
        kind: devices::kind(&input.kind).unwrap_or(ladm_domain::DeviceKind::Tablet),
        public_key: input.public_key.trim().to_string(),
    };

    match devices::enroll(&actor, &enrolment).await? {
        Enrolled::Enrolled | Enrolled::AlreadyEnrolled => Ok(Redirect::back()),
        Enrolled::Refused(reason) => invalid!(device_id => reason),
    }
}

/// Revokes a lost or compromised device (BR-SYN-09).
pub async fn revoke(
    admin: Authenticated<User>,
    Params(device_id): Params<String>,
    input: ValidRequest<NewRevocation>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&admin, Some(input.request().ip().to_string()));
    let after = input.after_sequence.map(|sequence| sequence as u64);

    match devices::revoke(&actor, &device_id, &input.reason, after).await? {
        Revoked::Revoked { .. } | Revoked::AlreadyRevoked => Ok(Redirect::back()),
        Revoked::UnknownDevice => Err(laravel::abort(404)),
    }
}
