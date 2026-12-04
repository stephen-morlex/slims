mod support;

use app::actions::replay::{self, Replay};
use ladm_domain::{DeviceKind, Enrolment, LandEvent, LockGrant, LockRelease};
use laravel::http::client;
use laravel::testing::prelude::*;
use signing::DeviceKey;
use support::{Hub, ownership, parcel, square};
use sync_core::{ChainHead, Outbox};

fn log_entry(position: i64, outcome: &str, envelope: &sync_core::Envelope) -> serde_json::Value {
    json!({
        "position": position,
        "outcome": outcome,
        "reason": null,
        "envelope": serde_json::to_string(envelope).unwrap(),
    })
}

#[laravel::test(app = support::county_app)]
async fn a_lost_relay_is_rebuilt_from_the_state_hub(app: Application) -> laravel::Result<()> {
    let tablet_key = DeviceKey::generate().unwrap();
    let tablet_public = tablet_key.public_key_base64();
    let mut tablet = Outbox::new("tablet-7", "test-county", tablet_key, ChainHead::genesis());
    let land = parcel(square(0.0));
    let recorded = tablet.seal(LandEvent::ParcelRecorded(land.clone()), "2026-12-01T09:00:00Z");
    let granted = tablet.seal(ownership(&land.parcel_id, "party-akol"), "2026-12-01T09:30:00Z");
    let lock_id = laravel::str::uuid().to_string();

    let mut hub = Hub::new();
    let feed = [
        hub.publish(LandEvent::DeviceEnrolled(Enrolment {
            device_id: "tablet-7".into(),
            office_id: "test-county".into(),
            kind: DeviceKind::Tablet,
            public_key: tablet_public,
        })),
        hub.publish(LandEvent::LockGranted(LockGrant {
            lock_id: lock_id.clone(),
            parcel_id: land.parcel_id.clone(),
            office_id: "test-county".into(),
            case_ref: "REG-7".into(),
            expires_at: "2099-01-01T00:00:00Z".into(),
        })),
        hub.publish(LandEvent::LockReleased(LockRelease {
            lock_id,
            parcel_id: land.parcel_id.clone(),
        })),
    ];
    let _http = client::fake()
        .with("ces-hub.test/api/sync/downstream*", hub.feed(&feed))
        .with(
            "ces-hub.test/api/sync/log*",
            json!([log_entry(4, "applied", &recorded), log_entry(9, "applied", &granted)]),
        );

    let Replay::Replayed(replayed) = replay::run().await? else {
        panic!("the replay was refused");
    };

    assert_eq!((replayed.restored, replayed.feed_applied), (2, 3));
    assert!(replayed.broken.is_empty());
    app.assert_database_has("parcels", json!({ "id": land.parcel_id }))
        .await;
    app.assert_database_has("rights", json!({ "party_ref": "party-akol", "status": "live" }))
        .await;
    let queued = laravel::db::query!("SELECT count(*) FROM sync_inbox WHERE forwarded_at IS NULL")
        .scalar::<i64>()
        .await?;
    assert_eq!(queued, Some(0));

    assert!(matches!(replay::run().await?, Replay::Refused(_)));

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn an_altered_log_entry_is_not_restored(_app: Application) -> laravel::Result<()> {
    let tablet_key = DeviceKey::generate().unwrap();
    let mut hub = Hub::new();
    let feed = [hub.publish(LandEvent::DeviceEnrolled(Enrolment {
        device_id: "tablet-7".into(),
        office_id: "test-county".into(),
        kind: DeviceKind::Tablet,
        public_key: tablet_key.public_key_base64(),
    }))];
    let mut tablet = Outbox::new("tablet-7", "test-county", tablet_key, ChainHead::genesis());
    let mut altered = tablet.seal(LandEvent::ParcelRecorded(parcel(square(0.0))), "2026-12-01T09:00:00Z");
    if let LandEvent::ParcelRecorded(land) = &mut altered.event {
        land.boundary_wkt = square(9.0);
    }
    let _http = client::fake()
        .with("ces-hub.test/api/sync/downstream*", hub.feed(&feed))
        .with("ces-hub.test/api/sync/log*", json!([log_entry(1, "applied", &altered)]));

    let Replay::Replayed(replayed) = replay::run().await? else {
        panic!("the replay was refused");
    };

    assert_eq!(replayed.restored, 0);
    assert_eq!(replayed.broken.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_state_serves_each_relay_only_its_offices_log(app: Application) -> laravel::Result<()> {
    let juba = support::Relay::enrolled("juba-relay", "juba-county").await?;
    let mut juba_tablet = support::Tablet::enrolled_as("juba-tab-1", "juba-county", DeviceKind::Tablet).await?;
    let mut wau_tablet = support::Tablet::enrolled_as("wau-tab-1", "wau-county", DeviceKind::Tablet).await?;
    for (tablet, offset) in [(&mut juba_tablet, 0.0), (&mut wau_tablet, 4.0)] {
        let envelope = tablet.record(&parcel(square(offset)));
        app.post("/api/sync/bundles")
            .header("content-type", "application/json")
            .body(tablet.bundle(&[envelope]))
            .await
            .assert_ok();
    }

    app.get("/api/sync/log?after=0").await.assert_unauthorized();
    let log = support::signed(&app, &juba, "GET", "/api/sync/log?after=0", None)
        .await
        .json();

    let entries = log.as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert!(entries[0]["envelope"].as_str().unwrap().contains("juba-tab-1"));

    Ok(())
}
