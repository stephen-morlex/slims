mod support;

use app::actions::maps::{self, Layer, Tile};
use app::actions::parcels;
use laravel::testing::prelude::*;
use support::{officer, parcel, square};

/// The tile at zoom `z` over the test parcels near Juba.
fn juba(z: u32) -> (u32, u32) {
    let n = f64::from(1u32 << z);
    let lat = 4.8505_f64.to_radians();
    let x = ((31.5805 + 180.0) / 360.0 * n) as u32;
    let y = ((1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * n) as u32;

    (x, y)
}

fn juba_tile(z: u32) -> Tile {
    let (x, y) = juba(z);
    Tile::new(z, x, y).unwrap()
}

fn tile_path(layer: &str, z: u32) -> String {
    let (x, y) = juba(z);
    format!("/map/tiles/{layer}/{z}/{x}/{y}")
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle.as_bytes())
}

#[laravel::test]
async fn a_parcel_tile_carries_the_parcels_inside_it(_app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;

    let tile = maps::tile(Layer::Parcels, juba_tile(14), None).await?;
    assert!(contains(&tile, &land.parcel_id), "the tile should name the parcel");

    let far_away = maps::tile(Layer::Parcels, Tile::new(14, 0, 0).unwrap(), None).await?;
    assert!(far_away.is_empty());

    Ok(())
}

#[laravel::test]
async fn protected_layers_are_drawn_with_their_rule(_app: Application) -> laravel::Result<()> {
    let geojson = r#"{ "type": "FeatureCollection", "features": [
        { "type": "Feature", "properties": { "code": "shrine-1", "kind": "shrine", "name_en": "Rain shrine grove" },
          "geometry": { "type": "Polygon", "coordinates": [[[31.5805, 4.8502], [31.5809, 4.8502],
              [31.5809, 4.8507], [31.5805, 4.8507], [31.5805, 4.8502]]] } }
    ] }"#;
    app::actions::protected_layers::import(geojson).await?;

    let tile = maps::tile(Layer::Protected, juba_tile(14), None).await?;

    assert!(contains(&tile, "shrine-1") && contains(&tile, "block"));

    Ok(())
}

#[laravel::test]
async fn parcels_are_left_out_of_tiles_seen_from_afar(_app: Application) -> laravel::Result<()> {
    parcels::record(&parcel(square(0.0)), None).await?;

    let tile = maps::tile(Layer::Parcels, juba_tile(maps::PARCELS_FROM_ZOOM - 1), None).await?;

    assert!(tile.is_empty());

    Ok(())
}

#[laravel::test]
async fn an_officer_fetches_tiles_over_http(app: Application) -> laravel::Result<()> {
    let surveyor = officer("SUR", None).await?;
    parcels::record(&parcel(square(0.0)), None).await?;

    app.get(tile_path("parcels", 14))
        .acting_as(&surveyor)
        .await
        .assert_ok()
        .assert_header("content-type", "application/vnd.mapbox-vector-tile");
    for layer in ["admin-units", "zoning", "protected"] {
        app.get(tile_path(layer, 12)).acting_as(&surveyor).await.assert_ok();
    }
    app.get(tile_path("roads", 14))
        .acting_as(&surveyor)
        .await
        .assert_not_found();
    app.get("/map/tiles/parcels/3/8/0")
        .acting_as(&surveyor)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_user_without_a_role_cannot_open_the_map(app: Application) -> laravel::Result<()> {
    let user = app::models::User::factory().create().await?;

    app.get("/map").acting_as(&user).await.assert_forbidden();
    app.get(tile_path("parcels", 14))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.get("/map/parcels?q=Terekeka")
        .acting_as(&user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_map_opens_on_a_chosen_parcel(app: Application) -> laravel::Result<()> {
    let surveyor = officer("SUR", None).await?;
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;

    app.get(format!("/map?parcel={}", land.parcel_id))
        .acting_as(&surveyor)
        .await
        .assert_inertia()
        .component("Map/Show")
        .equals("focus.id", land.parcel_id.as_str())
        .equals("focus.payam", "Gemmaiza")
        .equals("parcelsFromZoom", maps::PARCELS_FROM_ZOOM)
        .equals(
            "imagery.satellite",
            "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}",
        );

    Ok(())
}

#[laravel::test]
async fn parcels_are_found_by_id_or_place(app: Application) -> laravel::Result<()> {
    let auditor = officer("AUD", None).await?;
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let mut elsewhere = parcel(square(5.0));
    elsewhere.payam = "Tali".into();
    parcels::record(&elsewhere, None).await?;

    app.get(format!("/map/parcels?q={}", &land.parcel_id[..8]))
        .acting_as(&auditor)
        .await
        .assert_ok()
        .assert_json(json!([{ "id": land.parcel_id, "payam": "Gemmaiza" }]));
    let found = app.get("/map/parcels?q=tali").acting_as(&auditor).await.json();
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(found[0]["id"], elsewhere.parcel_id.as_str());
    assert!(found[0]["west"].as_f64().unwrap() < found[0]["east"].as_f64().unwrap());

    let wildcard = app.get("/map/parcels?q=%25%25").acting_as(&auditor).await.json();
    assert_eq!(wildcard, json!([]), "a % in the search is matched literally");

    Ok(())
}
