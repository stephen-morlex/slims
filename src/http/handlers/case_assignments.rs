use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::cases::{self, Acted};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewCaseAssignment {
    #[validate(required)]
    pub assignee_id: u64,
}

/// A case officer hands the case to someone who may hold it there (B5.1).
pub async fn store(
    officer: Authenticated<User>,
    Params(number): Params<String>,
    input: ValidRequest<NewCaseAssignment>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));

    match cases::assign(&officer, &actor, &number, input.assignee_id).await? {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(assignee_id => reason),
    }
}
