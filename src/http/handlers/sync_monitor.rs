use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::monitoring;
use crate::models::{User, UserPolicy};

/// Chain heads, lag per device, conflicts and refused events (B2.14).
pub async fn show(admin: Authenticated<User>) -> laravel::Result<Page> {
    admin.authorize(UserPolicy::manage_roles, ()).await?;

    Ok(inertia::render(
        "Sync/Monitor",
        props! {
            "overview" => monitoring::overview().await?,
        },
    ))
}
