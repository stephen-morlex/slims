mod support;

use app::actions::parcels::{self, Recorded, Upgraded};
use app::actions::protected_layers;
use ladm_domain::{Survey, SurveyMethod};
use laravel::testing::prelude::*;
use support::{officer, parcel, square};

/// A stock route running north through the middle of `square(0.0)`, 30 m wide, and a shrine grove in `square(3.0)`.
const LAYERS: &str = r#"{
    "type": "FeatureCollection",
    "features": [
        {
            "type": "Feature",
            "properties": { "code": "sr-gemmaiza-1", "kind": "stock_route", "name_en": "Gemmaiza stock route",
                            "name_ar": "مسار ماشية جميزة", "buffer_m": 15 },
            "geometry": { "type": "LineString", "coordinates": [[31.58045, 4.84], [31.58045, 4.86]] }
        },
        {
            "type": "Feature",
            "properties": { "code": "shrine-1", "kind": "shrine", "name_en": "Rain shrine grove" },
            "geometry": { "type": "Polygon", "coordinates": [[[31.5827, 4.8502], [31.5833, 4.8502],
                [31.5833, 4.8507], [31.5827, 4.8507], [31.5827, 4.8502]]] }
        }
    ]
}"#;

async fn load_layers() -> laravel::Result<()> {
    let imported = protected_layers::import(LAYERS).await?;
    assert_eq!(imported.saved, 2, "refused: {:?}", imported.refused);

    Ok(())
}

#[laravel::test]
async fn layers_are_imported_with_the_rule_for_their_kind(app: Application) -> laravel::Result<()> {
    load_layers().await?;

    app.assert_database_has(
        "protected_layers",
        json!({ "code": "sr-gemmaiza-1", "rule": "escalate" }),
    )
    .await;
    app.assert_database_has("protected_layers", json!({ "code": "shrine-1", "rule": "block" }))
        .await;
    let route = protected_layers::all()
        .await?
        .into_iter()
        .find(|layer| layer.code == "sr-gemmaiza-1")
        .unwrap();
    assert!(route.area_m2 > 50_000.0, "a 2 km route 30 m wide covers about 6 ha");

    Ok(())
}

#[laravel::test]
async fn a_point_without_a_buffer_or_an_unknown_kind_is_refused(_app: Application) -> laravel::Result<()> {
    let geojson = r#"{ "type": "FeatureCollection", "features": [
        { "type": "Feature", "properties": { "code": "wp-1", "kind": "water_point", "name_en": "Borehole" },
          "geometry": { "type": "Point", "coordinates": [31.6, 4.9] } },
        { "type": "Feature", "properties": { "code": "x-1", "kind": "mine", "name_en": "Quarry" },
          "geometry": { "type": "Point", "coordinates": [31.6, 4.9] } }
    ] }"#;

    let imported = protected_layers::import(geojson).await?;

    assert_eq!(imported.saved, 0);
    assert_eq!(imported.refused.len(), 2);
    assert!(imported.refused[0].1.contains("buffer_m"), "{:?}", imported.refused);

    Ok(())
}

#[laravel::test]
async fn a_parcel_across_a_stock_route_is_held_for_the_plc(app: Application) -> laravel::Result<()> {
    load_layers().await?;
    let parcel = parcel(square(0.0));

    let Recorded::Escalated(layers) = parcels::record(&parcel, None).await? else {
        panic!("expected an escalation");
    };

    assert_eq!(layers[0].code, "sr-gemmaiza-1");
    app.assert_database_has("parcels", json!({ "id": parcel.parcel_id, "status": "in_conflict" }))
        .await;
    app.assert_database_has(
        "protected_layer_conflicts",
        json!({ "parcel_id": parcel.parcel_id, "escalated_to": "PLC", "status": "open" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_parcel_taking_in_a_shrine_is_refused(app: Application) -> laravel::Result<()> {
    load_layers().await?;
    let parcel = parcel(square(2.5));

    assert_eq!(
        parcels::record(&parcel, None).await?,
        Recorded::Rejected("the boundary takes in a protected shrine")
    );
    app.assert_database_count("parcels", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_parcel_clear_of_every_layer_is_recorded(app: Application) -> laravel::Result<()> {
    load_layers().await?;

    assert_eq!(parcels::record(&parcel(square(1.0)), None).await?, Recorded::Clear);
    app.assert_database_count("protected_layer_conflicts", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_resurvey_into_a_shrine_is_refused(app: Application) -> laravel::Result<()> {
    load_layers().await?;
    let parcel = parcel(square(1.0));
    parcels::record(&parcel, None).await?;

    let survey = Survey {
        survey_id: laravel::str::uuid().to_string(),
        parcel_id: parcel.parcel_id.clone(),
        survey_method: SurveyMethod::Precise,
        boundary_wkt: square(2.5),
        surveyor_ref: "user:1".into(),
        accuracy_m: Some(0.5),
        reason: "walked the boundary again".into(),
    };

    assert_eq!(
        parcels::upgrade_geometry(&survey, None).await?,
        Upgraded::Rejected("the boundary takes in a protected shrine")
    );
    app.assert_database_has("parcels", json!({ "id": parcel.parcel_id, "version": 1 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn plc_members_and_administrators_see_the_layers_and_open_cases(app: Application) -> laravel::Result<()> {
    load_layers().await?;
    parcels::record(&parcel(square(0.0)), None).await?;

    for role in ["PLC", "ADM"] {
        let user = officer(role, None).await?;
        app.get("/protected-layers")
            .acting_as(&user)
            .await
            .assert_inertia()
            .component("Admin/ProtectedLayers")
            .equals("layers.0.code", "shrine-1")
            .equals("cases.0.layer_code", "sr-gemmaiza-1");
    }

    let surveyor = officer("SUR", None).await?;
    app.get("/protected-layers")
        .acting_as(&surveyor)
        .await
        .assert_forbidden();

    Ok(())
}
