mod support;

use app::actions::parcels::{self, Upgraded};
use ladm_domain::{LandEvent, Survey, SurveyMethod};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use support::{Tablet, bundle, officer, parcel, square};

fn survey(parcel_id: &str, method: SurveyMethod, wkt: String, reason: &str) -> Survey {
    Survey {
        survey_id: laravel::str::uuid().to_string(),
        parcel_id: parcel_id.into(),
        survey_method: method,
        boundary_wkt: wkt,
        surveyor_ref: "surveyor-1".into(),
        accuracy_m: Some(0.5),
        reason: reason.into(),
    }
}

/// A slightly larger square at the same place, as a better survey of the same field would give.
fn refined(offset: f64) -> String {
    let (x, y, side) = (31.58 + offset * 0.0009, 4.85, 0.00092);
    format!(
        "POLYGON(({x} {y},{x2} {y},{x2} {y2},{x} {y2},{x} {y}))",
        x2 = x + side,
        y2 = y + side
    )
}

async fn post_bundle(app: &Application, body: String) -> TestResponse {
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(body)
        .await
}

#[laravel::test]
async fn first_registration_is_version_one(_app: Application) -> laravel::Result<()> {
    let mut land = parcel(square(0.0));
    land.survey_method = SurveyMethod::Sketch;
    parcels::record(&land, None).await?;

    let versions = parcels::versions(&land.parcel_id).await?;
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].version, 1);
    assert_eq!(versions[0].reason, "first registration");
    assert_eq!(versions[0].survey_method, "sketch");

    Ok(())
}

#[laravel::test]
async fn a_better_survey_adds_a_version_and_keeps_the_old_one(_app: Application) -> laravel::Result<()> {
    let mut land = parcel(square(0.0));
    land.survey_method = SurveyMethod::Sketch;
    parcels::record(&land, None).await?;

    let upgrade = survey(
        &land.parcel_id,
        SurveyMethod::Precise,
        refined(0.0),
        "Precise survey replaces sketch",
    );
    assert!(matches!(
        parcels::upgrade_geometry(&upgrade, None).await?,
        Upgraded::Upgraded { version: 2, .. }
    ));

    let current = parcels::current(&land.parcel_id).await?.unwrap();
    assert_eq!((current.version, current.survey_method.as_str()), (2, "precise"));
    assert_eq!(current.accuracy_m, Some(0.5));
    let versions = parcels::versions(&land.parcel_id).await?;
    assert_eq!(
        versions.iter().map(|version| version.version).collect::<Vec<_>>(),
        [2, 1]
    );
    assert_eq!(versions[1].survey_method, "sketch");
    assert!(versions[0].area_m2 > versions[1].area_m2);

    // The same survey arriving twice changes nothing.
    assert_eq!(
        parcels::upgrade_geometry(&upgrade, None).await?,
        Upgraded::AlreadyApplied
    );

    Ok(())
}

#[laravel::test]
async fn a_weaker_survey_never_replaces_a_better_one(_app: Application) -> laravel::Result<()> {
    let mut land = parcel(square(0.0));
    land.survey_method = SurveyMethod::Precise;
    parcels::record(&land, None).await?;

    let sketch = survey(&land.parcel_id, SurveyMethod::Sketch, refined(0.0), "Redrawn by hand");
    assert_eq!(
        parcels::upgrade_geometry(&sketch, None).await?,
        Upgraded::Rejected("the new survey method is less accurate than the parcel's current one")
    );
    let no_reason = survey(&land.parcel_id, SurveyMethod::Precise, refined(0.0), " ");
    assert_eq!(
        parcels::upgrade_geometry(&no_reason, None).await?,
        Upgraded::Rejected("a geometry change needs a reason")
    );
    assert_eq!(parcels::current(&land.parcel_id).await?.unwrap().version, 1);

    Ok(())
}

#[laravel::test]
async fn a_new_boundary_that_overlaps_a_neighbour_opens_a_conflict(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    let neighbour = parcel(square(1.0));
    parcels::record(&land, None).await?;
    parcels::record(&neighbour, None).await?;

    let wider = survey(
        &land.parcel_id,
        SurveyMethod::Precise,
        "POLYGON((31.58 4.85,31.5815 4.85,31.5815 4.8509,31.58 4.8509,31.58 4.85))".into(),
        "Precise survey",
    );
    let Upgraded::Upgraded { conflicts, .. } = parcels::upgrade_geometry(&wider, None).await? else {
        panic!("the upgrade should apply");
    };
    assert_eq!(conflicts.len(), 1);
    assert_eq!(parcels::current(&land.parcel_id).await?.unwrap().status, "in_conflict");
    app.assert_database_has(
        "spatial_conflicts",
        json!({ "parcel_id": land.parcel_id, "overlapping_parcel_id": neighbour.parcel_id, "status": "open" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn versions_cannot_be_edited(_app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let parcel_id = land.parcel_id.clone();

    let edited = laravel::db::query!(
        "UPDATE parcel_versions SET reason = 'changed' WHERE parcel_id = CAST({parcel_id} AS uuid)"
    )
    .update()
    .await;
    assert!(edited.is_err());

    Ok(())
}

#[laravel::test]
async fn a_tablet_survey_upgrades_the_parcel_through_sync(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let mut land = parcel(square(0.0));
    land.survey_method = SurveyMethod::Sketch;
    let upgrade = survey(&land.parcel_id, SurveyMethod::HandheldGps, refined(0.0), "GPS walk");
    let downgrade = survey(&land.parcel_id, SurveyMethod::Sketch, refined(0.0), "Sketch again");

    post_bundle(
        &app,
        bundle(&[
            tablet.record(&land),
            tablet.seal(LandEvent::SurveyRecorded(upgrade)),
            tablet.seal(LandEvent::SurveyRecorded(downgrade)),
        ]),
    )
    .await
    .assert_ok()
    .assert_json(json!({
        "accepted": 3,
        "rejected": [{ "sequence": 3, "reason": "the new survey method is less accurate than the parcel's current one" }],
    }));
    assert_eq!(parcels::current(&land.parcel_id).await?.unwrap().version, 2);

    Ok(())
}

#[laravel::test]
async fn a_surveyor_upgrades_a_boundary_from_the_parcel_page(app: Application) -> laravel::Result<()> {
    let mut land = parcel(square(0.0));
    land.survey_method = SurveyMethod::Sketch;
    parcels::record(&land, None).await?;
    let surveyor = officer("SUR", None).await?;
    let clerk = officer("PLC", None).await?;
    let page = format!("/parcels/{}", land.parcel_id);

    app.get(&page)
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .component("Parcels/Show")
        .equals("canSurvey", false)
        .equals("versions.0.version", 1);
    app.post(format!("{page}/surveys"))
        .acting_as(&clerk)
        .form([
            ("survey_method", "precise"),
            ("boundary_wkt", refined(0.0).as_str()),
            ("reason", "x"),
        ])
        .await
        .assert_forbidden();

    app.post(format!("{page}/surveys"))
        .acting_as(&surveyor)
        .header("referer", page.as_str())
        .form([
            ("survey_method", "precise"),
            ("accuracy_m", "0.05"),
            ("boundary_wkt", refined(0.0).as_str()),
            ("reason", "Precise survey for the lease"),
        ])
        .await
        .assert_redirect();

    app.get(&page)
        .acting_as(&surveyor)
        .await
        .assert_inertia()
        .equals("canSurvey", true)
        .equals("parcel.version", 2)
        .equals("parcel.accuracy_m", 0.05)
        .equals("versions.0.reason", "Precise survey for the lease");
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "parcel", "action": "resurveyed" }),
    )
    .await;

    app.post(format!("{page}/surveys"))
        .acting_as(&surveyor)
        .header("referer", page.as_str())
        .form([
            ("survey_method", "sketch"),
            ("boundary_wkt", refined(0.0).as_str()),
            ("reason", "Redrawn"),
        ])
        .await
        .assert_invalid(&["survey_method"]);

    Ok(())
}
