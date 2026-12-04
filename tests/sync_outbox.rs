mod support;

use app::actions::sync;
use laravel::testing::prelude::*;
use signing::DeviceKey;
use support::{parcel, square};
use sync_core::ChainHead;

#[laravel::test]
async fn local_records_are_sealed_into_the_outbox_in_order(app: Application) -> laravel::Result<()> {
    let first = ladm_domain::LandEvent::ParcelRecorded(parcel(square(0.0)));
    let second = ladm_domain::LandEvent::ParcelRecorded(parcel(square(2.0)));

    sync::record_locally(first).await?;
    sync::record_locally(second).await?;

    let bundle = sync::pending_bundle().await?;
    let relay_key = laravel::config()
        .section::<app::config::sync::Sync>()
        .signing_key
        .clone()
        .unwrap();
    let public_key = DeviceKey::from_base64(&relay_key).unwrap().public_key_base64();
    let verified = sync_core::verify(&bundle, &sync_core::Keyring::single(&public_key), &ChainHead::genesis());

    assert_eq!(bundle.device_id, "test-relay");
    assert_eq!(verified.fresh.len(), 2);
    assert_eq!(verified.stopped, None);
    app.assert_database_count("parcels", 2).await;

    Ok(())
}

#[laravel::test]
async fn forwarded_events_leave_the_pending_bundle(_app: Application) -> laravel::Result<()> {
    sync::record_locally(ladm_domain::LandEvent::ParcelRecorded(parcel(square(0.0)))).await?;
    sync::record_locally(ladm_domain::LandEvent::ParcelRecorded(parcel(square(2.0)))).await?;

    assert_eq!(sync::mark_forwarded(1).await?, 1);

    let pending = sync::pending_bundle().await?;
    assert_eq!(pending.envelopes.len(), 1);
    assert_eq!(pending.envelopes[0].sequence, 2);

    Ok(())
}
