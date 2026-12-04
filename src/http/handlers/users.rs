use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::{access, accounts};
use crate::models::{User, UserPolicy};

/// Every account with its roles and idle time, so an administrator can match access to duties (US-ADM-01).
pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(UserPolicy::manage_roles, ()).await?;

    let mut users = Vec::new();
    for account in accounts::overview().await? {
        let roles = access::assignments(account.id as u64).await?;
        users.push(serde_json::json!({ "account": account, "roles": roles }));
    }

    Ok(inertia::render("Admin/Users", props! { "users" => users }))
}
