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
        .assert_json(json!({ "point": null, "parcels": [{ "id": land.parcel_id, "payam": "Gemmaiza" }] }));
    let found = app.get("/map/parcels?q=tali").acting_as(&auditor).await.json()["parcels"].clone();
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(found[0]["id"], elsewhere.parcel_id.as_str());
    assert!(found[0]["west"].as_f64().unwrap() < found[0]["east"].as_f64().unwrap());

    let wildcard = app.get("/map/parcels?q=%25%25").acting_as(&auditor).await.json();
    assert_eq!(wildcard["parcels"], json!([]), "a % in the search is matched literally");

    Ok(())
}

#[test]
fn coordinates_are_read_in_either_order() {
    assert_eq!(maps::parse_point("4.8505, 31.5805"), Some([31.5805, 4.8505]));
    assert_eq!(maps::parse_point("31.5805 4.8505"), Some([31.5805, 4.8505]));
    assert_eq!(maps::parse_point("-1.29, 36.82"), Some([36.82, -1.29]));
    assert_eq!(maps::parse_point("Deng Garang"), None);
    assert_eq!(maps::parse_point("1234"), None);
    assert_eq!(maps::parse_point("4.85, 31.58, 7"), None);
}

#[laravel::test]
async fn parcels_are_found_by_holder_name_or_coordinates(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::juba).await;
    let auditor = officer("AUD", None).await?;

    let by_name = app
        .get("/map/parcels?q=Juba%20City%20Council")
        .acting_as(&auditor)
        .await
        .json();
    assert_eq!(by_name["parcels"].as_array().unwrap().len(), 20);
    assert_eq!(by_name["parcels"][0]["holder"], "Juba City Council");

    let near = app
        .get("/map/parcels?q=4.8455,%2031.5925")
        .acting_as(&auditor)
        .await
        .json();
    assert_eq!(near["point"], json!([31.5925, 4.8455]));
    let parcels = near["parcels"].as_array().unwrap();
    assert!(!parcels.is_empty(), "the sample survey covers central Juba");
    assert!(
        parcels
            .iter()
            .all(|parcel| parcel["distance_m"].as_f64().unwrap() <= 200.0)
    );
    assert!(parcels[0]["holder"].is_string());

    Ok(())
}

#[laravel::test]
async fn the_juba_sample_covers_the_city_with_named_holders(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::juba).await;

    let counts = laravel::db::query!(
        "SELECT count(*) AS parcels,
                count(*) FILTER (WHERE NOT EXISTS (
                    SELECT 1 FROM rights
                    WHERE rights.parcel_id = parcels.id AND rights.status = 'live' AND rights.is_ownership_class
                )) AS unheld,
                count(DISTINCT payam) AS payams
         FROM parcels"
    )
    .select_one()
    .await?
    .unwrap();
    let (parcels, unheld, payams): (i64, i64, i64) = (
        counts.try_get("parcels")?,
        counts.try_get("unheld")?,
        counts.try_get("payams")?,
    );

    assert!(parcels > 10_000, "{parcels} parcels");
    assert_eq!(unheld, 0);
    assert_eq!(payams, 4);
    app.assert_database_has(
        "zoning_plans",
        json!({ "name": "Juba town plan 2025", "status": "adopted" }),
    )
    .await;

    Ok(())
}
