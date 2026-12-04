use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::audit;
use crate::models::{User, UserPolicy};

/// A record's full history for an auditor: who, when, from which device and why (US-AUD-01).
pub async fn show(
    user: Authenticated<User>,
    Params((entity_type, entity_id)): Params<(String, String)>,
) -> laravel::Result<Page> {
    user.authorize(UserPolicy::view_audit_trail, ()).await?;

    let entries = audit::history(&entity_type, &entity_id).await?;

    Ok(inertia::render(
        "Audit/Trail",
        props! {
            "entityType" => entity_type,
            "entityId" => entity_id,
            "entries" => entries,
        },
    ))
}
