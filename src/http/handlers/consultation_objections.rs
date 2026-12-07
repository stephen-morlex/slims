use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::cases::Acted;
use crate::actions::consultations::{self, Objection};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewObjection {
    #[validate(required, max_length(200))]
    pub objector_name: String,
    #[validate(required, max_length(10))]
    pub objector_gender: String,
    #[validate(required, max_length(4000))]
    pub grounds: String,
    #[validate(required, date)]
    pub raised_on: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ObjectionResponse {
    #[validate(required, max_length(20))]
    pub outcome: String,
    #[validate(required, max_length(4000))]
    pub response: String,
}

/// Logs an objection raised in a consultation (B5.3).
pub async fn store(
    officer: Authenticated<User>,
    Params((number, consultation_id)): Params<(String, i64)>,
    input: ValidRequest<NewObjection>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));
    let objection = Objection {
        objector_name: &input.objector_name,
        objector_gender: &input.objector_gender,
        grounds: &input.grounds,
        raised_on: &input.raised_on,
    };

    match consultations::raise_objection(&officer, &actor, &number, consultation_id, objection).await? {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(grounds => reason),
    }
}

/// Records how an objection was dealt with (B5.3).
pub async fn update(
    officer: Authenticated<User>,
    Params((number, consultation_id, objection_id)): Params<(String, i64, i64)>,
    input: ValidRequest<ObjectionResponse>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));
    let answered = consultations::answer_objection(
        &officer,
        &actor,
        &number,
        consultation_id,
        objection_id,
        &input.outcome,
        &input.response,
    )
    .await?;

    match answered {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(response => reason),
    }
}
