use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::admin_units;
use crate::models::{User, UserPolicy};

/// Every administrative unit by level, with its names and whether its boundary is loaded (B3.4).
pub async fn index(admin: Authenticated<User>) -> laravel::Result<Page> {
    admin.authorize(UserPolicy::manage_roles, ()).await?;

    Ok(inertia::render(
        "Admin/Units",
        props! { "units" => admin_units::all().await? },
    ))
}
