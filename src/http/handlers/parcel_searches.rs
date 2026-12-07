use laravel::prelude::*;

use crate::actions::access;
use crate::actions::maps::{self, ParcelHit};
use crate::models::User;

#[laravel::query]
pub struct ParcelSearch {
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

/// Parcels matching the map's search box, by ID or by place name (B3.9).
pub async fn index(
    user: Authenticated<User>,
    Query(search): Query<ParcelSearch>,
) -> laravel::Result<Json<Vec<ParcelHit>>> {
    if !access::views_map(&user).await? {
        return Err(laravel::abort(403));
    }
    if search.q.trim().chars().count() < 2 {
        return Ok(Json(Vec::new()));
    }

    Ok(Json(maps::search_parcels(&search.q).await?))
}
