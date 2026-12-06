mod support;

use app::actions::monitoring;
use ladm_domain::{DeviceKind, LandEvent, Transfer};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use support::{DEVICE, OFFICE, Tablet, bundle, officer, parcel, square};

async fn post_bundle(app: &Application, body: String) -> TestResponse {
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(body)
        .await
}

#[laravel::test]
async fn the_monitor_shows_each_devices_head_and_rejections(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let land = parcel(square(0.0));
    post_bundle(&app, bundle(&[tablet.record(&land)])).await.assert_ok();
    let transfer = LandEvent::RightTransferred(Transfer {
        rrr_id: laravel::str::uuid().to_string(),
        parcel_id: land.parcel_id.clone(),
        new_rrr_id: laravel::str::uuid().to_string(),
        to_party_ref: "party-deng".into(),
    });
    post_bundle(&app, bundle(&[tablet.seal(transfer)])).await.assert_ok();

    let admin = officer("ADM", None).await?;
    app.get("/sync")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Sync/Monitor")
        .equals("overview.devices.0.id", DEVICE)
        .equals("overview.devices.0.office_id", OFFICE)
        .equals("overview.devices.0.head_sequence", 2)
        .equals("overview.devices.0.rejected", 1)
        .equals("overview.devices.0.quiet", false)
        .equals("overview.problems.0.sequence", 2)
        .equals("overview.problems.0.outcome", "rejected")
        .equals("overview.problems.0.event_type", "right_transferred")
        .equals("overview.problems.0.reason", "the office holds no lock on this parcel");

    Ok(())
}

#[laravel::test]
async fn a_device_that_stops_sending_turns_quiet(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    post_bundle(&app, bundle(&[tablet.record(&parcel(square(0.0)))]))
        .await
        .assert_ok();
    Tablet::enrolled_as("tablet-never", OFFICE, DeviceKind::Tablet).await?;

    let devices = monitoring::devices().await?;
    let never = devices.iter().find(|device| device.id == "tablet-never").unwrap();
    assert!(never.quiet, "a device that never sent is quiet");
    assert_eq!(never.last_contact_at, None);
    assert!(!devices.iter().find(|device| device.id == DEVICE).unwrap().quiet);

    app.travel(25.hours());
    let devices = monitoring::devices().await?;
    let tablet = devices.iter().find(|device| device.id == DEVICE).unwrap();
    assert!(tablet.quiet);
    assert!(tablet.minutes_since_contact.unwrap() >= 25 * 60);

    Ok(())
}

#[laravel::test]
async fn the_own_chain_counts_what_waits_to_go_upstream(_app: Application) -> laravel::Result<()> {
    app::actions::parcels::record(&parcel(square(0.0)), None).await?;

    let own = monitoring::own_chain().await?;
    assert_eq!(own.device_id, "test-relay");
    assert_eq!(own.refused_upstream, 0);
    assert_eq!(own.upstream_feed_head, None);

    Ok(())
}

#[laravel::test]
async fn only_administrators_see_the_monitor(app: Application) -> laravel::Result<()> {
    let clerk = officer("PLC", None).await?;
    app.get("/sync").acting_as(&clerk).await.assert_forbidden();

    let admin = officer("ADM", None).await?;
    app.get("/sync")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("overview.quiet_after_hours", 24);

    Ok(())
}
