use laravel::prelude::*;

use crate::actions::access;
use crate::actions::maps::{self, SearchResult};
use crate::models::User;

#[laravel::query]
pub struct ParcelSearch {
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

/// Parcels matching the map's search box: by ID, holder name or place, or near typed coordinates (B3.9).
pub async fn index(
    user: Authenticated<User>,
    Query(search): Query<ParcelSearch>,
) -> laravel::Result<Json<SearchResult>> {
    if !access::views_map(&user).await? {
        return Err(laravel::abort(403));
    }
    if search.q.trim().chars().count() < 2 {
        return Ok(Json(SearchResult {
            point: None,
            parcels: Vec::new(),
        }));
    }

    Ok(Json(maps::search(&search.q).await?))
}
