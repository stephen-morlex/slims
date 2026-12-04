use laravel::auth::Auth;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::accounts;
use crate::actions::audit::{self, Change};
use crate::actions::login_codes::{self, Checked};
use crate::http::handlers::{auth_sessions, dashboard};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(anyone)]
pub struct LoginCode {
    #[validate(required, digits(6))]
    pub code: String,
}

pub async fn create(session: Session) -> laravel::Result<Response> {
    if !session.has("login.user_id") {
        return Ok(redirect!(auth_sessions::create).into_response());
    }

    Ok(inertia::render("Auth/LoginCode", props! {}).into_response())
}

/// Completes sign-in once the code from the SMS matches (B1.5).
pub async fn store(auth: Auth<User>, session: Session, input: ValidRequest<LoginCode>) -> laravel::Result<Redirect> {
    let Some(user_id) = session.get::<u64>("login.user_id") else {
        return Ok(redirect!(auth_sessions::create));
    };

    match login_codes::check(user_id, &input.code).await? {
        Checked::Valid => {}
        Checked::Wrong => invalid!(code => "That code is not right."),
        Checked::Expired => {
            session.forget("login.user_id");
            invalid!(code => "That code has expired. Sign in again to get a new one.");
        }
    }

    let user = User::find_or_fail(user_id).await?;
    if user.is_disabled() {
        session.forget("login.user_id");
        invalid!(code => "This account is disabled. Ask an administrator to restore it.");
    }

    session.forget("login.user_id");
    auth.login(&user).await?;
    accounts::touch(&user).await?;

    audit::record(
        &Actor::user(&user, Some(input.request().ip().to_string())),
        Change {
            entity_type: "user",
            entity_id: &user.id.to_string(),
            action: "signed_in",
            before: None,
            after: None,
            reason: None,
        },
    )
    .await?;

    Ok(Redirect::intended(dashboard::show, ()))
}
