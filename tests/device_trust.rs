mod support;

use app::actions::devices::{self, Revoked};
use app::support::actor::Actor;
use ladm_domain::{DeviceKind, Enrolment, LandEvent, Revocation};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use signing::DeviceKey;
use support::{DEVICE, OFFICE, Tablet, bundle, officer, parcel, square};

async fn post_bundle(app: &Application, body: String) -> TestResponse {
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(body)
        .await
}

#[laravel::test]
async fn a_revoked_device_is_refused_after_its_revocation_point(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let before = [tablet.record(&parcel(square(0.0))), tablet.record(&parcel(square(2.0)))];
    post_bundle(&app, bundle(&before[..1])).await.assert_ok();

    devices::revoke(&Actor::system(), DEVICE, "reported stolen", Some(2)).await?;
    let after = tablet.record(&parcel(square(4.0)));

    post_bundle(&app, bundle(&[before[1].clone(), after]))
        .await
        .assert_status(409)
        .assert_json(json!({
            "accepted": 1,
            "head_sequence": 2,
            "stopped": { "error": "revoked", "sequence": 3 },
        }));
    app.assert_database_count("parcels", 2).await;

    Ok(())
}

#[laravel::test]
async fn revocation_defaults_to_the_last_event_held(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    post_bundle(&app, bundle(&[tablet.record(&parcel(square(0.0)))]))
        .await
        .assert_ok();

    let outcome = devices::revoke(&Actor::system(), DEVICE, "reported stolen", None).await?;

    assert_eq!(outcome, Revoked::Revoked { after_sequence: 1 });
    post_bundle(&app, bundle(&[tablet.record(&parcel(square(2.0)))]))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn a_revoked_device_cannot_be_enrolled_again(_app: Application) -> laravel::Result<()> {
    let tablet = Tablet::enrolled().await?;
    devices::revoke(&Actor::system(), DEVICE, "reported stolen", None).await?;

    let again = devices::enroll(
        &Actor::system(),
        &Enrolment {
            device_id: DEVICE.into(),
            office_id: OFFICE.into(),
            kind: DeviceKind::Tablet,
            public_key: tablet.public_key.clone(),
        },
    )
    .await?;

    assert!(matches!(again, devices::Enrolled::Refused(_)));

    Ok(())
}

#[laravel::test]
async fn a_rotated_key_takes_over_and_the_old_key_is_refused(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let first = tablet.record(&parcel(square(0.0)));
    let rotation = tablet
        .outbox
        .rotate(DeviceKey::generate().unwrap(), "2026-12-04T09:05:00Z");
    let third = tablet.record(&parcel(square(2.0)));

    post_bundle(&app, bundle(&[first, rotation, third]))
        .await
        .assert_ok()
        .assert_json(json!({ "accepted": 3, "head_sequence": 3 }));
    app.assert_database_has("device_keys", json!({ "device_id": DEVICE, "from_sequence": 3 }))
        .await;

    let stale = Tablet::unenrolled();
    let mut thief = stale.outbox;
    thief.head = sync_core::ChainHead {
        sequence: 3,
        hash: laravel::db::query!("SELECT hash FROM sync_inbox WHERE sequence = 3")
            .scalar::<String>()
            .await?
            .unwrap(),
    };
    let forged = thief.seal(LandEvent::ParcelRecorded(parcel(square(4.0))), "2026-12-04T09:10:00Z");

    post_bundle(&app, bundle(&[forged]))
        .await
        .assert_status(409)
        .assert_json(json!({ "stopped": { "error": "bad_signature", "sequence": 4 } }));

    Ok(())
}

#[laravel::test]
async fn revocations_are_pushed_down_the_feed(_app: Application) -> laravel::Result<()> {
    Tablet::enrolled().await?;

    devices::revoke(&Actor::system(), DEVICE, "reported stolen", None).await?;

    let feed = app::actions::downstream::feed(0).await?;
    let types: Vec<_> = feed
        .envelopes
        .iter()
        .map(|envelope| serde_json::to_value(&envelope.event).unwrap()["type"].clone())
        .collect();
    assert_eq!(types, [json!("device_enrolled"), json!("device_revoked")]);

    Ok(())
}

#[laravel::test]
async fn a_relay_may_revoke_its_own_offices_tablets_but_a_tablet_may_not(app: Application) -> laravel::Result<()> {
    Tablet::enrolled().await?;
    let mut relay = Tablet::enrolled_as("terekeka-relay", OFFICE, DeviceKind::Relay).await?;
    let mut other = Tablet::enrolled_as("tablet-9", OFFICE, DeviceKind::Tablet).await?;
    let revoke = LandEvent::DeviceRevoked(Revocation {
        device_id: DEVICE.into(),
        after_sequence: 0,
        reason: "reported stolen".into(),
    });

    let from_tablet = other.seal(revoke.clone());
    post_bundle(&app, other.bundle(&[from_tablet]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [{ "reason": "only a relay may enrol or revoke devices" }] }));

    let from_relay = relay.seal(revoke);
    post_bundle(&app, relay.bundle(&[from_relay]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [] }));
    assert!(devices::find(DEVICE).await?.unwrap().is_revoked());

    Ok(())
}

#[laravel::test]
async fn an_administrator_enrols_and_revokes_devices(app: Application) -> laravel::Result<()> {
    let admin = officer("ADM", None).await?;
    let key = DeviceKey::generate().unwrap().public_key_base64();

    app.post("/devices")
        .acting_as(&admin)
        .form([
            ("device_id", "terekeka-tab-07"),
            ("office_id", OFFICE),
            ("kind", "tablet"),
            ("public_key", key.as_str()),
        ])
        .await
        .assert_redirect();
    app.post("/devices/terekeka-tab-07/revocation")
        .acting_as(&admin)
        .form([("reason", "reported stolen")])
        .await
        .assert_redirect();

    app.get("/devices")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Devices")
        .equals("devices.0.id", "terekeka-tab-07")
        .equals("devices.0.revoked_reason", "reported stolen");

    Ok(())
}

#[laravel::test]
async fn only_administrators_manage_devices(app: Application) -> laravel::Result<()> {
    let registrar = officer("REG", None).await?;
    Tablet::enrolled().await?;

    app.get("/devices").acting_as(&registrar).await.assert_forbidden();
    app.post(format!("/devices/{DEVICE}/revocation"))
        .acting_as(&registrar)
        .form([("reason", "reported stolen")])
        .await
        .assert_forbidden();

    Ok(())
}
