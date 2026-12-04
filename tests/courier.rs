mod support;

use app::actions::courier::{self, Exported, Import};
use app::actions::{parcel_locks, parcels};
use ladm_domain::{DeviceKind, LandEvent, LockGrant};
use laravel::testing::prelude::*;
use signing::DeviceKey;
use support::{HUB_SECRET, Hub, Relay, Tablet, own_public_key, parcel, square};
use sync_core::{Bundle, CourierPackage, CourierReceipt};

#[laravel::test]
async fn the_state_imports_a_relays_usb_package(app: Application) -> laravel::Result<()> {
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;
    let mut tablet = Tablet::enrolled_as("juba-tab-1", "juba-county", DeviceKind::Tablet).await?;
    let envelopes = vec![tablet.record(&parcel(square(0.0))), tablet.record(&parcel(square(2.0)))];
    let package = CourierPackage {
        from: juba.id.clone(),
        to: "test-relay".into(),
        created_at: "2026-12-04T08:00:00Z".into(),
        bundles: vec![Bundle {
            device_id: "juba-tab-1".into(),
            envelopes,
        }],
        ..CourierPackage::default()
    };
    let sealed = package.seal(&juba.key, &own_public_key()).unwrap();

    let Import::Imported(imported) = courier::import(&sealed).await? else {
        panic!("the package was refused");
    };

    assert_eq!((imported.accepted, imported.duplicates), (2, 0));
    app.assert_database_count("parcels", 2).await;

    let Import::Imported(again) = courier::import(&sealed).await? else {
        panic!("the package was refused");
    };
    assert_eq!((again.accepted, again.duplicates), (0, 2));

    Ok(())
}

#[laravel::test]
async fn a_package_from_an_unknown_sender_or_for_another_tier_is_refused(_app: Application) -> laravel::Result<()> {
    let stranger = DeviceKey::generate().unwrap();
    let package = CourierPackage {
        from: "stranger".into(),
        to: "test-relay".into(),
        ..CourierPackage::default()
    };
    let unsigned = package.seal(&stranger, &own_public_key()).unwrap();
    assert!(matches!(courier::import(&unsigned).await?, Import::Refused(_)));

    let juba = Relay::enrolled("juba-relay", "juba-county").await?;
    let misaddressed = CourierPackage {
        from: juba.id.clone(),
        to: "wau-hub".into(),
        ..CourierPackage::default()
    };
    let sealed = misaddressed.seal(&juba.key, &own_public_key()).unwrap();
    assert!(matches!(courier::import(&sealed).await?, Import::Refused(_)));

    let for_someone_else = package.seal(&stranger, &stranger.public_key_base64()).unwrap();
    assert!(matches!(courier::import(&for_someone_else).await?, Import::Refused(_)));

    Ok(())
}

#[laravel::test]
async fn the_state_writes_a_package_only_its_relay_can_open(_app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;
    parcel_locks::acquire(
        &app::support::actor::Actor::system(),
        &land.parcel_id,
        "juba-county",
        "REG-7",
    )
    .await?;

    let Exported::Sealed(sealed) = courier::export_down("juba-relay").await? else {
        panic!("no package was written");
    };

    let state_key = own_public_key();
    let package = CourierPackage::open(&sealed, &juba.key, |_| Some(state_key.clone())).unwrap();
    let feed = package.downstream.unwrap();
    assert_eq!(feed.device_id, "test-relay#downstream");
    assert!(
        feed.envelopes
            .iter()
            .any(|envelope| matches!(envelope.event, LandEvent::LockGranted(_)))
    );
    assert!(CourierPackage::open(&sealed, &DeviceKey::generate().unwrap(), |_| Some(state_key.clone())).is_err());

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn a_relay_exports_upward_and_imports_the_states_answer(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let mut tablet = Tablet::enrolled_as("tablet-7", "test-county", DeviceKind::Tablet).await?;
    let recorded = tablet.record(&parcel(square(4.0)));
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(tablet.bundle(&[recorded]))
        .await
        .assert_ok();

    let Exported::Sealed(sealed) = courier::export_up().await? else {
        panic!("no package was written");
    };
    let hub_key = DeviceKey::from_base64(HUB_SECRET).unwrap();
    let relay_key = own_public_key();
    let up = CourierPackage::open(&sealed, &hub_key, |_| Some(relay_key.clone())).unwrap();
    let chains: Vec<_> = up.bundles.iter().map(|bundle| bundle.device_id.as_str()).collect();
    assert_eq!(chains, ["test-relay", "tablet-7"]);

    let mut hub = Hub::new();
    let lock = hub.publish(LandEvent::LockGranted(LockGrant {
        lock_id: laravel::str::uuid().to_string(),
        parcel_id: land.parcel_id.clone(),
        office_id: "test-county".into(),
        case_ref: "REG-7".into(),
        expires_at: "2099-01-01T00:00:00Z".into(),
    }));
    let down = CourierPackage {
        from: "ces-hub".into(),
        to: "test-relay".into(),
        created_at: "2026-12-05T08:00:00Z".into(),
        downstream: Some(Bundle {
            device_id: "ces-hub#downstream".into(),
            envelopes: vec![lock],
        }),
        receipts: vec![
            CourierReceipt {
                device_id: "test-relay".into(),
                head_sequence: 1,
            },
            CourierReceipt {
                device_id: "tablet-7".into(),
                head_sequence: 1,
            },
        ],
        ..CourierPackage::default()
    };
    let answer = down.seal(&hub_key, &relay_key).unwrap();

    let Import::Imported(imported) = courier::import(&answer).await? else {
        panic!("the package was refused");
    };

    assert_eq!(imported.receipts, 2);
    assert!(parcel_locks::is_held_by(&land.parcel_id, "test-county").await?);
    let queued = laravel::db::query!(
        "SELECT (SELECT count(*) FROM sync_inbox WHERE forwarded_at IS NULL)
              + (SELECT count(*) FROM sync_outbox WHERE forwarded_at IS NULL)"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(queued, Some(0));

    Ok(())
}

#[laravel::test]
async fn courier_commands_write_and_read_package_files(app: Application) -> laravel::Result<()> {
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;
    // Command arguments are parsed shell-style, which eats Windows backslashes, so pass a relative path.
    let path = format!("target/slims-{}.courier", laravel::str::uuid());

    app.command(&format!("sync:courier-export {path} --to=juba-relay"))
        .await
        .assert_successful();
    let sealed = std::fs::read(&path)?;
    let state_key = own_public_key();
    assert!(CourierPackage::open(&sealed, &juba.key, |_| Some(state_key.clone())).is_ok());

    std::fs::remove_file(&path)?;

    Ok(())
}
