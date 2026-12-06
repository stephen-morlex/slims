//! Sync monitoring (B2.14): chain heads, lag per device, conflicts and refused events, so the
//! administrator sees which tablet or relay has gone quiet and what the chain turned away.

use laravel::db;
use serde::Serialize;

use crate::config::sync::sync;

/// A device or relay counts as quiet after this long without a bundle.
pub const QUIET_AFTER_HOURS: i64 = 24;
/// How many recent problems the dashboard lists.
pub const RECENT_PROBLEMS: i64 = 25;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Overview {
    pub own: OwnChain,
    pub devices: Vec<DeviceLag>,
    pub problems: Vec<Problem>,
    pub quiet_after_hours: i64,
}

/// This tier's own outbox, and how far behind the tier above it stands.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct OwnChain {
    pub device_id: String,
    pub head_sequence: Option<i64>,
    pub unforwarded: i64,
    pub oldest_unforwarded_minutes: Option<i64>,
    pub refused_upstream: i64,
    pub downstream_head: Option<i64>,
    pub upstream_feed_head: Option<i64>,
}

/// One device's chain as this tier holds it.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct DeviceLag {
    pub id: String,
    pub office_id: String,
    pub kind: String,
    pub revoked: bool,
    pub head_sequence: Option<i64>,
    pub last_contact_at: Option<String>,
    pub minutes_since_contact: Option<i64>,
    pub unforwarded: i64,
    pub conflicts: i64,
    pub rejected: i64,
    pub refused_upstream: i64,
    pub quiet: bool,
}

/// An event this tier, or the tier above, did not apply as sent.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Problem {
    pub device_id: String,
    pub sequence: i64,
    pub event_type: Option<String>,
    pub outcome: String,
    pub reason: Option<String>,
    pub received_at: String,
}

pub async fn overview() -> laravel::Result<Overview> {
    Ok(Overview {
        own: own_chain().await?,
        devices: devices().await?,
        problems: problems().await?,
        quiet_after_hours: QUIET_AFTER_HOURS,
    })
}

pub async fn own_chain() -> laravel::Result<OwnChain> {
    let sync = sync();
    let now = laravel::now().timestamp();
    let device_id = sync.device_id.clone();
    let upstream_chain = sync
        .upstream()
        .map(|upstream| format!("{}#downstream", upstream.device_id))
        .unwrap_or_default();

    db::query!(
        "SELECT {device_id}::text AS device_id,
                (SELECT max(sequence) FROM sync_outbox) AS head_sequence,
                (SELECT count(*) FROM sync_outbox WHERE forwarded_at IS NULL) AS unforwarded,
                (SELECT floor(extract(epoch FROM ({now} - min(created_at))) / 60)::bigint
                 FROM sync_outbox WHERE forwarded_at IS NULL) AS oldest_unforwarded_minutes,
                (SELECT count(*) FROM sync_outbox WHERE upstream_outcome = 'refused') AS refused_upstream,
                (SELECT max(sequence) FROM sync_downstream) AS downstream_head,
                (SELECT sequence FROM sync_heads WHERE chain = {upstream_chain}) AS upstream_feed_head"
    )
    .select_one_as::<OwnChain>()
    .await?
    .ok_or_else(|| laravel::Error::msg("the sync overview query returned no row"))
}

pub async fn devices() -> laravel::Result<Vec<DeviceLag>> {
    let now = laravel::now().timestamp();
    let quiet_minutes = QUIET_AFTER_HOURS * 60;

    db::query!(
        "SELECT d.id, d.office_id, d.kind, d.revoked_at IS NOT NULL AS revoked,
                s.head_sequence,
                to_char(s.last_contact AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS last_contact_at,
                floor(extract(epoch FROM ({now} - s.last_contact)) / 60)::bigint AS minutes_since_contact,
                coalesce(s.unforwarded, 0) AS unforwarded,
                coalesce(s.conflicts, 0) AS conflicts,
                coalesce(s.rejected, 0) AS rejected,
                coalesce(s.refused_upstream, 0) AS refused_upstream,
                d.revoked_at IS NULL
                    AND (s.last_contact IS NULL
                         OR extract(epoch FROM ({now} - s.last_contact)) / 60 > {quiet_minutes}) AS quiet
         FROM devices d
         LEFT JOIN (
             SELECT device_id,
                    max(sequence) AS head_sequence,
                    max(received_at) AS last_contact,
                    count(*) FILTER (WHERE forwarded_at IS NULL) AS unforwarded,
                    count(*) FILTER (WHERE outcome = 'conflict') AS conflicts,
                    count(*) FILTER (WHERE outcome = 'rejected') AS rejected,
                    count(*) FILTER (WHERE upstream_outcome = 'refused') AS refused_upstream
             FROM sync_inbox GROUP BY device_id
         ) s ON s.device_id = d.id
         ORDER BY quiet DESC, d.office_id, d.id"
    )
    .select_as()
    .await
}

pub async fn problems() -> laravel::Result<Vec<Problem>> {
    let limit = RECENT_PROBLEMS;

    db::query!(
        "SELECT device_id, sequence, envelope->'event'->>'type' AS event_type,
                CASE WHEN upstream_outcome = 'refused' THEN 'refused_upstream' ELSE outcome END AS outcome,
                coalesce(upstream_reason, reason) AS reason,
                to_char(received_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS received_at
         FROM sync_inbox
         WHERE outcome IN ('conflict', 'rejected') OR upstream_outcome = 'refused'
         ORDER BY received_at DESC, position DESC
         LIMIT {limit}"
    )
    .select_as()
    .await
}
