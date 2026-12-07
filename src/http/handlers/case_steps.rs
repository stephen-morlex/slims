use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::cases::{self, Acted};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct CompletedStep {
    #[validate(required, max_length(2000))]
    pub note: String,
}

/// The officer holding the case completes its step and moves it on (B5.1).
pub async fn store(
    officer: Authenticated<User>,
    Params(number): Params<String>,
    input: ValidRequest<CompletedStep>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));

    match cases::advance(&officer, &actor, &number, &input.note).await? {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(note => reason),
    }
}
