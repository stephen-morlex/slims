use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::cases::Acted;
use crate::actions::deadlines;
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewCaseDeadline {
    #[validate(required, max_length(40))]
    pub period: String,
    #[validate(required, max_length(10))]
    pub began_on: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MetDeadline {
    #[validate(required, max_length(2000))]
    pub note: String,
}

/// An officer who works the case starts a statutory period on it (B5.6).
pub async fn store(
    officer: Authenticated<User>,
    Params(number): Params<String>,
    input: ValidRequest<NewCaseDeadline>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));

    match deadlines::start(&officer, &actor, &number, &input.period, &input.began_on).await? {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(period => reason),
    }
}

/// An officer who works the case marks a duty met (B5.6).
pub async fn update(
    officer: Authenticated<User>,
    Params((number, deadline_id)): Params<(String, i64)>,
    input: ValidRequest<MetDeadline>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));

    match deadlines::meet(&officer, &actor, &number, deadline_id, &input.note).await? {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(note => reason),
    }
}
