use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::actions::access;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let locale = crate::support::locale::current(request);
        let user: Option<crate::models::User> = request.user().await?;
        let can = match &user {
            Some(user) => permissions(user).await?,
            None => serde_json::Value::Null,
        };
        let auth = user.map(|user| serde_json::json!({ "name": user.name, "email": user.email }));

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => auth,
            can => can,
            tier => tier_summary(),
            locale => serde_json::json!({ "lang": locale.code(), "dir": locale.dir() }),
            t => locale.dictionary(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

/// Which pages the officer may open, so the navigation only offers those; each handler still checks for itself.
async fn permissions(user: &crate::models::User) -> laravel::Result<serde_json::Value> {
    Ok(serde_json::json!({
        "administer": access::is_admin(user).await?,
        "handleEvidence": access::handles_evidence(user).await?,
        "requestLocks": access::requests_locks(user).await?,
        "viewMap": access::views_map(user).await?,
    }))
}

/// This server's tier for the header badge, with any settings that stop it running properly (B1.4).
fn tier_summary() -> serde_json::Value {
    let sync = crate::config::sync::sync();

    serde_json::json!({
        "tier": sync.tier(),
        "label": sync.tier().map(|tier| tier.label()).unwrap_or("Unknown tier"),
        "office": sync.office_id,
        "authority": sync.authority(),
        "problems": sync.problems(),
    })
}
