use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::actions::access;
use crate::actions::maps::{self, Layer, Tile};
use crate::models::User;

#[laravel::query]
pub struct TileFilters {
    /// Only the zoning in force on this date, as the zoning check shows it.
    pub on: Option<Date>,
}

/// One layer's vector tile for the map viewer (B3.9).
pub async fn show(
    user: Authenticated<User>,
    Params((layer, z, x, y)): Params<(String, u32, u32, u32)>,
    Query(filters): Query<TileFilters>,
) -> laravel::Result<Response> {
    if !access::views_map(&user).await? {
        return Err(laravel::abort(403));
    }
    let (Some(layer), Some(tile)) = (Layer::parse(&layer), Tile::new(z, x, y)) else {
        return Err(laravel::abort(404));
    };

    Ok(maps::tile(layer, tile, filters.on).await?.with_headers([
        ("content-type", "application/vnd.mapbox-vector-tile"),
        ("cache-control", "private, max-age=60"),
    ]))
}
