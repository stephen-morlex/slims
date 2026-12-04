//! Account lifecycle: activity tracking and disabling accounts left dormant (BR-GEN-10).

use laravel::db;
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::actions::rule_sets;
use crate::models::User;
use crate::support::actor::Actor;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct AccountSummary {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub last_active_at: Option<String>,
    pub disabled_at: Option<String>,
    pub disabled_reason: Option<String>,
    pub days_idle: i32,
}

/// Disables every account idle for longer than the rule set allows; returns how many it disabled.
pub async fn disable_dormant() -> laravel::Result<u64> {
    let days = rule_sets::current().await?.dormant_account_days();
    let now = laravel::now().timestamp();

    db::transaction(async |_| {
        let ids = db::query!(
            "UPDATE users SET disabled_at = {now}, disabled_reason = 'dormant'
             WHERE disabled_at IS NULL
               AND coalesce(last_active_at, created_at) < {now} - make_interval(days => {days})
             RETURNING id"
        )
        .update_returning_all_as::<i64>()
        .await?;

        let reason = format!("no activity for {days} days");
        for id in &ids {
            audit::record(
                &Actor::system(),
                Change {
                    entity_type: "user",
                    entity_id: &id.to_string(),
                    action: "disabled",
                    before: None,
                    after: Some(&serde_json::json!({ "disabled_reason": "dormant" })),
                    reason: Some(&reason),
                },
            )
            .await?;
        }

        Ok(ids.len() as u64)
    })
    .await
}

/// Records that the user was active, at most once an hour to keep writes down on slow relays.
pub async fn touch(user: &User) -> laravel::Result<()> {
    let (id, now) = (user.id as i64, laravel::now().timestamp());

    db::query!(
        "UPDATE users SET last_active_at = {now}
         WHERE id = {id} AND (last_active_at IS NULL OR last_active_at < {now} - interval '1 hour')"
    )
    .update()
    .await?;

    Ok(())
}

/// Every account with its idle time, most idle first, for the administrator (US-ADM-01).
pub async fn overview() -> laravel::Result<Vec<AccountSummary>> {
    let now = laravel::now().timestamp();

    db::query!(
        "SELECT id, name, email, phone,
                to_char(last_active_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS last_active_at,
                to_char(disabled_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS disabled_at,
                disabled_reason,
                extract(day FROM {now} - coalesce(last_active_at, created_at))::int AS days_idle
         FROM users ORDER BY days_idle DESC, id"
    )
    .select_as()
    .await
}
