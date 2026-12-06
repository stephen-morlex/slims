use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::{access, dashboard};
use crate::models::User;

#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let roles = access::assignments(user.id).await?;

    Ok(inertia::render(
        "Dashboard",
        props! {
            "user" => &*user,
            "roles" => roles,
            "totals" => dashboard::totals().await?,
            "activity" => dashboard::activity().await?,
        },
    ))
}
