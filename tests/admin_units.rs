mod support;

use app::actions::admin_units;
use app::actions::parcels::{self, Upgraded};
use ladm_domain::{Survey, SurveyMethod};
use laravel::testing::prelude::*;
use support::{officer, parcel, square};

const TEREKEKA: &str = include_str!("../database/fixtures/terekeka.geojson");

/// A square of about 100 m whose west fifth lies in Gemmaiza and the rest in Tali, across the payam border.
fn across_the_payam_border() -> String {
    let (x, y, side) = (31.6 - 0.0002, 4.85, 0.0009);
    format!(
        "POLYGON(({x} {y},{x2} {y},{x2} {y2},{x} {y2},{x} {y}))",
        x2 = x + side,
        y2 = y + side
    )
}

fn feature(code: &str, level: &str, parent: Option<&str>, ring: [(f64, f64); 2]) -> serde_json::Value {
    let [(x1, y1), (x2, y2)] = ring;
    json!({
        "type": "Feature",
        "properties": { "code": code, "level": level, "name_en": code, "name_ar": null, "parent": parent },
        "geometry": { "type": "Polygon", "coordinates": [[[x1, y1], [x2, y1], [x2, y2], [x1, y2], [x1, y1]]] },
    })
}

fn collection(features: Vec<serde_json::Value>) -> String {
    json!({ "type": "FeatureCollection", "features": features }).to_string()
}

#[laravel::test]
async fn units_import_from_geojson_with_their_names_and_boundaries(app: Application) -> laravel::Result<()> {
    let imported = admin_units::import(TEREKEKA).await?;

    assert_eq!(imported.saved, 4);
    assert!(imported.refused.is_empty(), "{:?}", imported.refused);
    app.assert_database_has(
        "admin_units",
        json!({ "path": "ces.terekeka.gemmaiza", "level": "payam", "name": "Gemmaiza", "name_ar": "جميزة",
                "parent_path": "ces.terekeka" }),
    )
    .await;
    assert!(admin_units::all().await?.iter().all(|unit| unit.has_boundary));

    Ok(())
}

#[laravel::test]
async fn parents_are_saved_before_their_children_whatever_the_order(_app: Application) -> laravel::Result<()> {
    let reversed = collection(vec![
        feature("ss.x.y", "payam", Some("ss.x"), [(10.0, 10.0), (10.5, 10.5)]),
        feature("ss.x", "county", Some("ss"), [(10.0, 10.0), (11.0, 11.0)]),
        feature("ss", "state", None, [(9.0, 9.0), (12.0, 12.0)]),
    ]);

    let imported = admin_units::import(&reversed).await?;

    assert_eq!(imported.saved, 3);
    assert!(imported.refused.is_empty(), "{:?}", imported.refused);

    Ok(())
}

#[laravel::test]
async fn a_unit_must_sit_one_level_below_its_parent(app: Application) -> laravel::Result<()> {
    let wrong = collection(vec![
        feature("ss", "state", None, [(9.0, 9.0), (12.0, 12.0)]),
        feature("ss.skipped", "payam", Some("ss"), [(10.0, 10.0), (10.5, 10.5)]),
        feature("orphan", "county", None, [(10.0, 10.0), (11.0, 11.0)]),
        feature("ss.lost", "county", Some("nowhere"), [(10.0, 10.0), (11.0, 11.0)]),
        feature("ss.odd", "district", Some("ss"), [(10.0, 10.0), (11.0, 11.0)]),
    ]);

    let imported = admin_units::import(&wrong).await?;

    assert_eq!(imported.saved, 1);
    let refused: Vec<&str> = imported.refused.iter().map(|(code, _)| code.as_str()).collect();
    for code in ["ss.skipped", "orphan", "ss.lost", "ss.odd"] {
        assert!(
            refused.contains(&code),
            "{code} should be refused: {:?}",
            imported.refused
        );
    }
    app.assert_database_missing("admin_units", json!({ "path": "ss.skipped" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_point_falls_in_its_state_county_and_payam(_app: Application) -> laravel::Result<()> {
    admin_units::import(TEREKEKA).await?;

    let units: Vec<String> = admin_units::at_point(31.58, 4.85)
        .await?
        .into_iter()
        .map(|unit| unit.path)
        .collect();

    assert_eq!(units, ["ces", "ces.terekeka", "ces.terekeka.gemmaiza"]);

    Ok(())
}

#[laravel::test]
async fn a_parcel_is_filed_under_the_units_it_lies_in(app: Application) -> laravel::Result<()> {
    admin_units::import(TEREKEKA).await?;
    let land = parcel(square(0.0));

    let assignment = admin_units::assign(&land.boundary_wkt).await?.expect("inside Terekeka");
    assert_eq!(
        assignment.county.as_ref().map(|unit| unit.path.as_str()),
        Some("ces.terekeka")
    );
    assert_eq!(
        assignment.payam.as_ref().map(|unit| unit.name.as_str()),
        Some("Gemmaiza")
    );
    assert!(assignment.straddles.is_empty());

    parcels::record(&land, None).await?;
    app.assert_database_has(
        "parcels",
        json!({ "id": land.parcel_id, "county": "Terekeka", "payam": "Gemmaiza",
                "admin_unit_path": "ces.terekeka.gemmaiza" }),
    )
    .await;
    app.assert_database_missing("audit_events", json!({ "entity_id": land.parcel_id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_parcel_across_a_border_goes_to_the_unit_holding_most_of_it(app: Application) -> laravel::Result<()> {
    admin_units::import(TEREKEKA).await?;
    let mut land = parcel(across_the_payam_border());
    land.payam = "Tali".into();

    let assignment = admin_units::assign(&land.boundary_wkt).await?.expect("inside Terekeka");
    assert_eq!(assignment.payam.as_ref().map(|unit| unit.name.as_str()), Some("Tali"));
    assert_eq!(assignment.straddles.len(), 1);
    assert_eq!(assignment.straddles[0].level, "payam");
    assert_eq!(
        assignment.straddles[0].units,
        ["ces.terekeka.tali", "ces.terekeka.gemmaiza"]
    );

    parcels::record(&land, None).await?;
    app.assert_database_has("parcels", json!({ "id": land.parcel_id, "payam": "Tali" }))
        .await;
    app.assert_database_has(
        "audit_events",
        json!({ "entity_id": land.parcel_id, "action": "straddles_admin_units" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_geometry_overrides_a_county_and_payam_that_disagree(app: Application) -> laravel::Result<()> {
    admin_units::import(TEREKEKA).await?;
    let mut land = parcel(square(0.0));
    (land.county, land.payam) = ("Juba".into(), "Kator".into());

    parcels::record(&land, None).await?;

    app.assert_database_has(
        "parcels",
        json!({ "id": land.parcel_id, "county": "Terekeka", "payam": "Gemmaiza" }),
    )
    .await;
    app.assert_database_has(
        "audit_events",
        json!({ "entity_id": land.parcel_id, "action": "admin_units_from_geometry" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn without_unit_boundaries_the_given_county_and_payam_stand(app: Application) -> laravel::Result<()> {
    let mut land = parcel(square(0.0));
    (land.county, land.payam) = ("Juba".into(), "Kator".into());

    parcels::record(&land, None).await?;

    app.assert_database_has(
        "parcels",
        json!({ "id": land.parcel_id, "county": "Juba", "payam": "Kator" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_resurvey_refiles_the_parcel_from_its_new_geometry(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    admin_units::import(TEREKEKA).await?;

    let upgraded = parcels::upgrade_geometry(
        &Survey {
            survey_id: laravel::str::uuid().to_string(),
            parcel_id: land.parcel_id.clone(),
            survey_method: SurveyMethod::Precise,
            boundary_wkt: square(0.0),
            surveyor_ref: "surveyor-1".into(),
            accuracy_m: Some(0.5),
            reason: "precise resurvey".into(),
        },
        None,
    )
    .await?;

    assert!(matches!(upgraded, Upgraded::Upgraded { version: 2, .. }));
    app.assert_database_has(
        "parcels",
        json!({ "id": land.parcel_id, "admin_unit_path": "ces.terekeka.gemmaiza" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn administrators_see_the_units_by_level(app: Application) -> laravel::Result<()> {
    admin_units::import(TEREKEKA).await?;
    let admin = officer("ADM", None).await?;

    app.get("/admin-units")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Units")
        .has("units.3")
        .missing("units.4")
        .equals("units.2.name_ar", "جميزة");

    Ok(())
}

#[laravel::test]
async fn other_officers_cannot_open_the_units_page(app: Application) -> laravel::Result<()> {
    let surveyor = officer("SUR", None).await?;

    app.get("/admin-units").acting_as(&surveyor).await.assert_forbidden();

    Ok(())
}
