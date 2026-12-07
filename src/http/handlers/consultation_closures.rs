use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::cases::Acted;
use crate::actions::consultations;
use crate::models::User;
use crate::support::actor::Actor;

/// Closes a consultation's record, after which the case's consultation guard passes (B5.3).
pub async fn store(
    officer: Authenticated<User>,
    Params((number, consultation_id)): Params<(String, i64)>,
    request: Request,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(request.ip().to_string()));

    match consultations::close(&officer, &actor, &number, consultation_id).await? {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(consultation => reason),
    }
}
