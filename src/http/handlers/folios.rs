use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::{access, certificates, folios, parcel_locks};
use crate::config::sync::sync;
use crate::models::User;

#[laravel::query]
#[derive(serde::Serialize)]
pub struct FolioFilters {
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

/// The folio register, searched by folio number, parcel ID or holder name (B4.3).
pub async fn index(user: Authenticated<User>, Query(filters): Query<FolioFilters>) -> laravel::Result<Page> {
    if !access::reads_evidence(&user).await? {
        return Err(laravel::abort(403));
    }

    Ok(inertia::render(
        "Folios/Index",
        props! {
            "folios" => folios::search(Some(&filters.q)).await?,
            "filters" => filters,
        },
    ))
}

/// A folio's rights and encumbrances in priority order (BR-REG-03).
pub async fn show(user: Authenticated<User>, Params(folio_id): Params<String>) -> laravel::Result<Page> {
    if !access::reads_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let Some(folio) = folios::find(&folio_id).await? else {
        return Err(laravel::abort(404));
    };
    let entries = folios::entries(&folio.id).await?;
    let can_register = folio.status == "open" && access::registers(&user).await?;
    let lock_held = can_register && parcel_locks::is_held_by(&folio.parcel_id, &sync().office_id).await?;
    let certificates = certificates::for_folio(&folio.id).await?;

    Ok(inertia::render(
        "Folios/Show",
        props! {
            "folio" => folio,
            "entries" => entries,
            "canRegister" => can_register,
            "lockHeld" => lock_held,
            "canIssue" => can_register,
            "certificates" => certificates,
        },
    ))
}
