use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::support::locale::SESSION_KEY;

#[laravel::input]
#[validate(anyone)]
pub struct ChooseLocale {
    #[validate(required, one_of("en", "ar"))]
    pub locale: String,
}

/// Switches the interface language for this session, signed in or not (B1.12).
pub async fn store(session: Session, choice: ValidRequest<ChooseLocale>) -> laravel::Result<Redirect> {
    session.put(SESSION_KEY, choice.locale.clone());

    Ok(Redirect::back())
}
