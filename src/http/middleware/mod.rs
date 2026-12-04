mod handle_inertia_requests;

use laravel::auth::Auth;
use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

use crate::actions::accounts;
use crate::actions::audit::{self, Change};
use crate::models::User;
use crate::support::actor::Actor;

/// Signs out disabled accounts on their next request and records activity for the dormancy rule.
#[middleware]
pub async fn track_activity(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await? {
        if user.is_disabled() {
            auth.logout().await?;

            return Ok(Redirect::to("/login").into_response());
        }

        accounts::touch(&user).await?;
    }

    Ok(next.run(request).await)
}

/// Records every request that can change data, whatever its outcome, in the audit log (B1.9).
#[middleware]
pub async fn audit_writes(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok(next.run(request).await);
    }

    let (method, path, ip) = (
        request.method().to_string(),
        request.path().to_string(),
        request.ip().to_string(),
    );
    let response = next.run(request).await;

    let actor = match auth.user().await? {
        Some(user) => Actor::user(&user, Some(ip)),
        None => Actor {
            ip_address: Some(ip),
            ..Actor::system()
        },
    };
    let after = serde_json::json!({ "status": response.status().as_u16() });

    audit::record(
        &actor,
        Change {
            entity_type: "http_request",
            entity_id: &path,
            action: &method,
            before: None,
            after: Some(&after),
            reason: None,
        },
    )
    .await?;

    Ok(response)
}
