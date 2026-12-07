use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::deadlines;
use crate::models::User;

/// The officer's own deadline reminders, breaches and escalations, unread first (B5.6).
pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Deadlines/Alerts",
        props! { "alerts" => deadlines::alerts_for(&user).await? },
    ))
}

pub async fn update(user: Authenticated<User>, Params(alert_id): Params<i64>) -> laravel::Result<Redirect> {
    if !deadlines::mark_read(&user, alert_id).await? {
        return Err(laravel::abort(404));
    }

    Ok(Redirect::back())
}
