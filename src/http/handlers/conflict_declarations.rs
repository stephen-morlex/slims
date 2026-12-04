use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::actions::coi;
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewConflictDeclaration {
    #[validate(max_length(200))]
    pub party_ref: Option<String>,
    #[validate(required, max_length(2000))]
    pub reason: String,
}

/// An officer steps away from a case they have an interest in (US-CLA-04).
pub async fn store(
    officer: Authenticated<User>,
    Params(case_ref): Params<String>,
    input: ValidRequest<NewConflictDeclaration>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));
    let party = input.party_ref.as_deref().filter(|party| !party.is_empty());

    coi::declare(&officer, &actor, &case_ref, party, &input.reason).await?;

    Ok(Redirect::back())
}
