use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::decisions::{self, Decided};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewOutcome {
    #[validate(required)]
    pub approve: bool,
    #[validate(required, max_length(4000))]
    pub reasons: String,
}

/// The second officer settles a proposed decision (BR-GEN-03).
pub async fn store(
    officer: Authenticated<User>,
    Params(decision_id): Params<String>,
    input: ValidRequest<NewOutcome>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));

    match decisions::decide(&officer, &actor, &decision_id, input.approve, &input.reasons).await? {
        Decided::Approved | Decided::Rejected => Ok(Redirect::back()),
        Decided::Refused(reason) => invalid!(reasons => reason),
    }
}
