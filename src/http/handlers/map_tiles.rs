use laravel::prelude::*;

use crate::actions::access;
use crate::actions::maps::{self, Layer, Tile};
use crate::models::User;

/// One layer's vector tile for the map viewer (B3.9).
pub async fn show(
    user: Authenticated<User>,
    Params((layer, z, x, y)): Params<(String, u32, u32, u32)>,
) -> laravel::Result<Response> {
    if !access::views_map(&user).await? {
        return Err(laravel::abort(403));
    }
    let (Some(layer), Some(tile)) = (Layer::parse(&layer), Tile::new(z, x, y)) else {
        return Err(laravel::abort(404));
    };

    Ok(maps::tile(layer, tile).await?.with_headers([
        ("content-type", "application/vnd.mapbox-vector-tile"),
        ("cache-control", "private, max-age=60"),
    ]))
}
