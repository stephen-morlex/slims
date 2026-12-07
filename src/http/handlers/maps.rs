use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::{access, maps};
use crate::config;
use crate::models::User;

#[laravel::query]
pub struct MapFocus {
    #[validate(max_length(36))]
    pub parcel: Option<String>,
}

/// The map viewer, opened on the whole register or on one parcel (B3.9).
pub async fn show(user: Authenticated<User>, Query(focus): Query<MapFocus>) -> laravel::Result<Page> {
    if !access::views_map(&user).await? {
        return Err(laravel::abort(403));
    }
    let focus = match focus.parcel.as_deref() {
        Some(parcel) => maps::find_parcel(parcel).await?,
        None => None,
    };
    let settings = config::maps::maps();

    Ok(inertia::render(
        "Map/Show",
        props! {
            "extent" => maps::extent().await?,
            "focus" => focus,
            "basemap" => settings.basemap_url,
            "basemapAttribution" => settings.basemap_attribution,
            "parcelsFromZoom" => maps::PARCELS_FROM_ZOOM,
            "maxZoom" => maps::MAX_ZOOM,
        },
    ))
}
