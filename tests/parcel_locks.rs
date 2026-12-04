mod support;

use app::actions::parcels;
use laravel::testing::prelude::*;
use support::{Relay, parcel, signed, square};

async fn recorded_parcel_id() -> laravel::Result<String> {
    let parcel = parcel(square(0.0));
    parcels::record(&parcel, None).await?;

    Ok(parcel.parcel_id)
}

fn lock_request(parcel_id: &str, case_ref: &str) -> Option<serde_json::Value> {
    Some(json!({ "parcel_id": parcel_id, "case_ref": case_ref }))
}

#[laravel::test]
async fn a_relay_can_lock_a_free_parcel_for_its_office(app: Application) -> laravel::Result<()> {
    let parcel_id = recorded_parcel_id().await?;
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;

    signed(
        &app,
        &juba,
        "POST",
        "/api/parcel-locks",
        lock_request(&parcel_id, "ALLOC-1"),
    )
    .await
    .assert_status(201)
    .assert_json(json!({ "parcel_id": parcel_id, "office_id": "juba-county" }));

    Ok(())
}

#[laravel::test]
async fn a_second_office_cannot_lock_a_locked_parcel(app: Application) -> laravel::Result<()> {
    let parcel_id = recorded_parcel_id().await?;
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;
    let kajo_keji = Relay::enrolled("kajo-keji-relay", "kajo-keji-county").await?;
    signed(
        &app,
        &juba,
        "POST",
        "/api/parcel-locks",
        lock_request(&parcel_id, "ALLOC-1"),
    )
    .await
    .assert_status(201);

    signed(
        &app,
        &kajo_keji,
        "POST",
        "/api/parcel-locks",
        lock_request(&parcel_id, "ALLOC-9"),
    )
    .await
    .assert_status(409)
    .assert_json_path("lock.office_id", "juba-county");

    Ok(())
}

#[laravel::test]
async fn a_released_lock_frees_the_parcel(app: Application) -> laravel::Result<()> {
    let parcel_id = recorded_parcel_id().await?;
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;
    let kajo_keji = Relay::enrolled("kajo-keji-relay", "kajo-keji-county").await?;
    let lock = signed(
        &app,
        &juba,
        "POST",
        "/api/parcel-locks",
        lock_request(&parcel_id, "ALLOC-1"),
    )
    .await
    .json();
    let path = format!("/api/parcel-locks/{}", lock["id"].as_str().unwrap());

    signed(&app, &kajo_keji, "DELETE", &path, None).await.assert_not_found();
    signed(&app, &juba, "DELETE", &path, None).await.assert_no_content();

    signed(
        &app,
        &kajo_keji,
        "POST",
        "/api/parcel-locks",
        lock_request(&parcel_id, "ALLOC-9"),
    )
    .await
    .assert_status(201);

    Ok(())
}

#[laravel::test]
async fn an_expired_lock_can_be_taken_over(app: Application) -> laravel::Result<()> {
    let parcel_id = recorded_parcel_id().await?;
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;
    let kajo_keji = Relay::enrolled("kajo-keji-relay", "kajo-keji-county").await?;
    signed(
        &app,
        &juba,
        "POST",
        "/api/parcel-locks",
        lock_request(&parcel_id, "ALLOC-1"),
    )
    .await
    .assert_status(201);

    app.travel(61.minutes());

    signed(
        &app,
        &kajo_keji,
        "POST",
        "/api/parcel-locks",
        lock_request(&parcel_id, "ALLOC-9"),
    )
    .await
    .assert_status(201);

    Ok(())
}

#[laravel::test]
async fn locking_an_unknown_parcel_is_not_found(app: Application) -> laravel::Result<()> {
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;

    signed(
        &app,
        &juba,
        "POST",
        "/api/parcel-locks",
        lock_request(&laravel::str::uuid().to_string(), "X"),
    )
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_lock_request_needs_a_parcel_and_a_case(app: Application) -> laravel::Result<()> {
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;

    signed(
        &app,
        &juba,
        "POST",
        "/api/parcel-locks",
        Some(json!({ "case_ref": "X" })),
    )
    .await
    .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn an_unsigned_or_forged_lock_request_is_refused(app: Application) -> laravel::Result<()> {
    let parcel_id = recorded_parcel_id().await?;
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;

    app.post("/api/parcel-locks")
        .json(json!({ "parcel_id": parcel_id, "case_ref": "ALLOC-1" }))
        .await
        .assert_unauthorized();

    let mut forged = app.post("/api/parcel-locks");
    for (name, value) in juba.headers("POST", "/api/parcel-locks", b"{}") {
        forged = forged.header(name, value);
    }
    forged
        .json(json!({ "parcel_id": parcel_id, "case_ref": "ALLOC-1" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_tablet_cannot_ask_for_a_lock_directly(app: Application) -> laravel::Result<()> {
    let parcel_id = recorded_parcel_id().await?;
    let key = signing::DeviceKey::generate().unwrap();
    support::enroll(
        "tablet-3",
        "juba-county",
        ladm_domain::DeviceKind::Tablet,
        &key.public_key_base64(),
    )
    .await?;
    let tablet = Relay {
        id: "tablet-3".into(),
        office_id: "juba-county".into(),
        key,
    };

    signed(
        &app,
        &tablet,
        "POST",
        "/api/parcel-locks",
        lock_request(&parcel_id, "ALLOC-1"),
    )
    .await
    .assert_unauthorized();

    Ok(())
}
