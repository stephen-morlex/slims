//! The figures on the default dashboard (shadcn dashboard-01): register totals, open work and
//! sync health for this tier, and daily recording activity for the chart.

use laravel::db;
use serde::Serialize;

/// How many days of activity the chart can show.
pub const ACTIVITY_DAYS: i64 = 90;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Totals {
    pub parcels: i64,
    pub parcels_last_30_days: i64,
    pub live_rights: i64,
    pub rights_last_30_days: i64,
    pub open_conflicts: i64,
    pub conflicts_last_30_days: i64,
    pub devices: i64,
    pub quiet_devices: i64,
}

/// One day of recording: parcels surveyed and rights registered.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Day {
    pub date: String,
    pub parcels: i64,
    pub rights: i64,
}

pub async fn totals() -> laravel::Result<Totals> {
    let now = laravel::now().timestamp();
    let quiet_minutes = crate::actions::monitoring::QUIET_AFTER_HOURS * 60;

    db::query!(
        "SELECT (SELECT count(*) FROM parcels) AS parcels,
                (SELECT count(*) FROM parcels WHERE created_at > {now} - interval '30 days') AS parcels_last_30_days,
                (SELECT count(*) FROM rights WHERE status = 'live') AS live_rights,
                (SELECT count(*) FROM rights WHERE created_at > {now} - interval '30 days') AS rights_last_30_days,
                (SELECT count(*) FROM spatial_conflicts WHERE status = 'open') AS open_conflicts,
                (SELECT count(*) FROM spatial_conflicts WHERE created_at > {now} - interval '30 days')
                    AS conflicts_last_30_days,
                (SELECT count(*) FROM devices WHERE revoked_at IS NULL) AS devices,
                (SELECT count(*) FROM devices d WHERE d.revoked_at IS NULL AND coalesce(
                    (SELECT extract(epoch FROM ({now} - max(i.received_at))) / 60 FROM sync_inbox i WHERE i.device_id = d.id)
                        > {quiet_minutes}, true)) AS quiet_devices"
    )
    .select_one_as::<Totals>()
    .await?
    .ok_or_else(|| laravel::Error::msg("the dashboard totals query returned no row"))
}

/// Every day of the last 90, oldest first, including days with nothing recorded.
pub async fn activity() -> laravel::Result<Vec<Day>> {
    let now = laravel::now().timestamp();
    let days = ACTIVITY_DAYS - 1;

    db::query!(
        "SELECT to_char(day, 'YYYY-MM-DD') AS date,
                (SELECT count(*) FROM parcels p
                 WHERE (p.created_at AT TIME ZONE 'UTC')::date = day) AS parcels,
                (SELECT count(*) FROM rights r
                 WHERE (r.created_at AT TIME ZONE 'UTC')::date = day) AS rights
         FROM generate_series(
             (({now} AT TIME ZONE 'UTC')::date - {days}::int),
             ({now} AT TIME ZONE 'UTC')::date,
             interval '1 day'
         ) AS day
         ORDER BY day"
    )
    .select_as()
    .await
}
