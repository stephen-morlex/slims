use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::actions::audit::{self, Change};
use crate::actions::{accounts, login_codes};
use crate::config;
use crate::http::handlers::{dashboard, login_codes as code_pages};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("Auth/Login", props! { "smsCode" => config::login::login().sms_code })
}

/// Checks the password, then either signs in or, with `LOGIN_SMS_CODE` on, sends a one-time code by SMS
/// and keeps who is mid-sign-in in the session.
pub async fn store(auth: Auth<User>, session: Session, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());
    rate_limit::check(&key, limit).await??;

    let Some(user) = auth.validate(&login.email, &login.password).await? else {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "These credentials do not match our records.");
    };
    rate_limit::clear(&key).await?;

    if user.is_disabled() {
        invalid!(email => "This account is disabled. Ask an administrator to restore it.");
    }
    if !config::login::login().sms_code {
        return sign_in(&auth, &user, login.request().ip().to_string()).await;
    }
    let Some(phone) = user.phone.clone() else {
        invalid!(email => "No phone number is registered for this account. Ask an administrator to add one.");
    };

    login_codes::send(&user, &phone).await?;
    session.put("login.user_id", user.id);

    Ok(redirect!(code_pages::create))
}

/// Starts the officer's session once every sign-in step has passed, and records it in the audit log.
pub async fn sign_in(auth: &Auth<User>, user: &User, ip: String) -> laravel::Result<Redirect> {
    auth.login(user).await?;
    accounts::touch(user).await?;

    audit::record(
        &Actor::user(user, Some(ip)),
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

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/login"))
}
