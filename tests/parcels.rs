mod support;

use app::actions::parcels::{self, Recorded};
use laravel::testing::prelude::*;
use support::{parcel, square};

#[laravel::test]
async fn a_parcel_on_free_land_is_recorded(app: Application) -> laravel::Result<()> {
    let parcel = parcel(square(0.0));

    assert_eq!(parcels::record(&parcel, None).await?, Recorded::Clear);

    app.assert_database_has("parcels", json!({ "id": parcel.parcel_id, "status": "recorded" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_overlapping_parcel_opens_a_conflict_case(app: Application) -> laravel::Result<()> {
    let first = parcel(square(0.0));
    let second = parcel(square(0.5));
    parcels::record(&first, None).await?;

    let Recorded::InConflict(overlaps) = parcels::record(&second, None).await? else {
        panic!("expected a conflict");
    };

    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].parcel_id, first.parcel_id);
    assert!(overlaps[0].overlap_m2 > 4_000.0, "half of a 100 m square overlaps");
    app.assert_database_has("parcels", json!({ "id": second.parcel_id, "status": "in_conflict" }))
        .await;
    app.assert_database_has("spatial_conflicts", json!({ "status": "open" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn neighbours_sharing_a_boundary_do_not_conflict(app: Application) -> laravel::Result<()> {
    parcels::record(&parcel(square(0.0)), None).await?;

    assert_eq!(parcels::record(&parcel(square(1.0)), None).await?, Recorded::Clear);
    app.assert_database_count("spatial_conflicts", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_invalid_boundary_is_rejected(_app: Application) -> laravel::Result<()> {
    let bowtie = parcel("POLYGON((31.58 4.85,31.581 4.851,31.581 4.85,31.58 4.851,31.58 4.85))".into());
    let garbage = parcel("not a polygon".into());

    assert!(matches!(parcels::record(&bowtie, None).await?, Recorded::Rejected(_)));
    assert!(matches!(parcels::record(&garbage, None).await?, Recorded::Rejected(_)));

    Ok(())
}
