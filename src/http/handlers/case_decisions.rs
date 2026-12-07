use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::cases::{self, Acted};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct ProposedCaseDecision {
    #[validate(required, one_of("granted", "refused"))]
    pub outcome: String,
    #[validate(required, max_length(4000))]
    pub reasons: String,
}

/// An officer proposes the case's outcome; a second officer confirms it at `/decisions/{id}/outcome`.
pub async fn store(
    officer: Authenticated<User>,
    Params(number): Params<String>,
    input: ValidRequest<ProposedCaseDecision>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));

    match cases::propose(&officer, &actor, &number, &input.outcome, &input.reasons).await? {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(reasons => reason),
    }
}
