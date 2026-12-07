use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::work_queues;
use crate::models::User;

/// The officer's own queue of open cases across their roles and jurisdictions, overdue first (B5.8).
pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    let queue = work_queues::for_officer(&user).await?;

    Ok(inertia::render(
        "WorkQueue/Index",
        props! { "queues" => queue.queues, "items" => queue.items, "userId" => user.id },
    ))
}
