use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::cases::Acted;
use crate::actions::consultations::{self, Signatory};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewSignatory {
    #[validate(required, max_length(200))]
    pub name: String,
    #[validate(required, max_length(40))]
    pub role: String,
    #[validate(required, max_length(10))]
    pub gender: String,
    #[validate(required, max_length(20))]
    pub mark: String,
    #[validate(max_length(200))]
    pub witnessed_by: Option<String>,
}

/// Records someone who signed or thumbprinted a consultation's minutes (B5.3).
pub async fn store(
    officer: Authenticated<User>,
    Params((number, consultation_id)): Params<(String, i64)>,
    input: ValidRequest<NewSignatory>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));
    let signatory = Signatory {
        name: &input.name,
        role: &input.role,
        gender: &input.gender,
        mark: &input.mark,
        witnessed_by: input.witnessed_by.as_deref(),
    };

    match consultations::add_signatory(&officer, &actor, &number, consultation_id, signatory).await? {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(name => reason),
    }
}
