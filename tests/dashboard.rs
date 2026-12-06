mod support;

use app::actions::{dashboard, parcels};
use laravel::testing::prelude::*;
use support::{officer, parcel, square};

#[laravel::test]
async fn the_dashboard_counts_the_register(app: Application) -> laravel::Result<()> {
    parcels::record(&parcel(square(0.0)), None).await?;
    parcels::record(&parcel(square(2.0)), None).await?;
    let clerk = officer("PLC", None).await?;

    app.get("/dashboard")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("totals.parcels", 2)
        .equals("totals.parcels_last_30_days", 2)
        .equals("totals.live_rights", 0)
        .equals("totals.open_conflicts", 0);

    Ok(())
}

#[laravel::test]
async fn activity_covers_ninety_days_ending_today(_app: Application) -> laravel::Result<()> {
    parcels::record(&parcel(square(0.0)), None).await?;

    let days = dashboard::activity().await?;
    assert_eq!(days.len(), 90);
    let today = days.last().unwrap();
    assert_eq!(today.date, laravel::now().format("%Y-%m-%d").to_string());
    assert_eq!(today.parcels, 1);
    assert_eq!(days.iter().map(|day| day.parcels).sum::<i64>(), 1);

    Ok(())
}
