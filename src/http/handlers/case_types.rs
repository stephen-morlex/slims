use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::{access, case_types};
use crate::models::User;

/// Every version of each case type with its steps, roles, deadlines and guards (B5.2), read-only.
pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    if !access::is_admin(&user).await? {
        return Err(laravel::abort(403));
    }

    Ok(inertia::render(
        "Admin/CaseTypes",
        props! {
            "caseTypes" => case_types::current().await?,
            "guards" => land_rules::GUARDS.iter().map(|guard| guard.name()).collect::<Vec<_>>(),
        },
    ))
}
