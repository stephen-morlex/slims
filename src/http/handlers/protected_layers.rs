use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::{access, protected_layers};
use crate::models::User;

/// The protected layers and the parcels held for the Payam Land Council (B3.7, US-PLC-05).
pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    if !access::is_admin(&user).await? && !access::holds(user.id, &["PLC"], None).await? {
        return Err(laravel::abort(403));
    }

    Ok(inertia::render(
        "Admin/ProtectedLayers",
        props! {
            "layers" => protected_layers::all().await?,
            "cases" => protected_layers::open_cases().await?,
        },
    ))
}
