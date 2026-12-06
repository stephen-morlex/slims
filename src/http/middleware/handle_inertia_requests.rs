use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let locale = crate::support::locale::current(request);
        let user: Option<crate::models::User> = request.user().await?;
        let auth = user.map(|user| serde_json::json!({ "name": user.name, "email": user.email }));

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => auth,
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
