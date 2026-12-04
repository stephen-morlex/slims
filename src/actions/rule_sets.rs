//! Versioned, dated regulation parameters (s.101, BR-GEN-08): a new version changes ceilings,
//! tolerances and periods without a code change.

use std::collections::BTreeMap;

use ladm_domain::{LandEvent, RuleSetPublication};
use land_rules::RuleSet;
use laravel::db;
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::actions::decisions::{self, Proposed};
use crate::actions::downstream;
use crate::models::User;
use crate::support::actor::Actor;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct RuleSetRow {
    pub id: i64,
    pub version: Option<i32>,
    pub status: String,
    pub effective_from: String,
    pub gazette_ref: String,
    pub decision_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Proposal {
    Proposed { rule_set_id: i64, decision_id: String },
    Refused(String),
}

/// The rule set in force now: the highest published version whose effective date has passed.
pub async fn current() -> laravel::Result<RuleSet> {
    let now = laravel::now().timestamp();

    let row = db::query!(
        "SELECT id, version FROM rule_sets
         WHERE status = 'published' AND effective_from <= {now}
         ORDER BY version DESC LIMIT 1"
    )
    .select_one()
    .await?
    .ok_or_else(|| laravel::Error::msg("no rule set is in force"))?;
    let (id, version): (i64, i32) = (row.try_get("id")?, row.try_get("version")?);

    let values = db::query!("SELECT key, value FROM rule_parameters WHERE rule_set_id = {id}")
        .select()
        .await?
        .iter()
        .map(|row| Ok((row.try_get::<String>("key")?, row.try_get::<f64>("value")?)))
        .collect::<laravel::Result<BTreeMap<_, _>>>()?;

    Ok(RuleSet {
        version: version as u32,
        values,
    })
}

pub async fn all() -> laravel::Result<Vec<RuleSetRow>> {
    db::query!(
        "SELECT id, version, status, gazette_ref, decision_id::text AS decision_id,
                to_char(effective_from AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS effective_from
         FROM rule_sets ORDER BY id DESC"
    )
    .select_as()
    .await
}

/// Proposes a new version; it takes effect only once a second officer approves it (US-LC-02).
pub async fn propose(
    proposer: &User,
    actor: &Actor,
    effective_from: laravel::time::Timestamp,
    gazette_ref: &str,
    values: &BTreeMap<String, f64>,
) -> laravel::Result<Proposal> {
    if crate::config::sync::sync().upstream().is_some() {
        return Ok(Proposal::Refused(
            "rule sets are published at the top tier and reach this office by sync".into(),
        ));
    }
    if let Err(error) = RuleSet::validate(values) {
        return Ok(Proposal::Refused(error.to_string()));
    }
    if effective_from < laravel::now().timestamp() {
        return Ok(Proposal::Refused("a rule set cannot take effect in the past".into()));
    }

    db::transaction(async |_| {
        let now = laravel::now().timestamp();
        let rule_set_id: i64 = db::query!(
            "INSERT INTO rule_sets (status, effective_from, gazette_ref, created_at)
             VALUES ('proposed', {effective_from}, {gazette_ref}, {now}) RETURNING id"
        )
        .insert_returning_id()
        .await?
        .expect("inserted rule set ID");

        for (key, value) in values {
            db::query!("INSERT INTO rule_parameters (rule_set_id, key, value) VALUES ({rule_set_id}, {key}, {value})")
                .insert()
                .await?;
        }

        let subject = format!("rule_set:{rule_set_id}");
        let reasons = format!("Publish rule set under {gazette_ref}");
        let decision =
            match decisions::propose(proposer, actor, decisions::PUBLISH_RULE_SET, &subject, None, &reasons).await? {
                Proposed::Opened(decision_id) => decision_id,
                Proposed::Refused(reason) => return Ok(Proposal::Refused(reason)),
            };

        db::query!("UPDATE rule_sets SET decision_id = CAST({decision} AS uuid) WHERE id = {rule_set_id}")
            .update()
            .await?;

        let after =
            serde_json::json!({ "gazette_ref": gazette_ref, "effective_from": effective_from, "values": values });
        let entity_id = rule_set_id.to_string();
        audit::record(
            actor,
            Change {
                entity_type: "rule_set",
                entity_id: &entity_id,
                action: "proposed",
                before: None,
                after: Some(&after),
                reason: Some(&reasons),
            },
        )
        .await?;

        Ok(Proposal::Proposed {
            rule_set_id,
            decision_id: decision,
        })
    })
    .await
}

pub(crate) enum Settled {
    Published,
    Rejected,
    Refused(String),
}

/// Applies an approved or rejected publication decision to its rule set.
pub(crate) async fn settle(rule_set_id: i64, approved: bool) -> laravel::Result<Settled> {
    if !approved {
        db::query!("UPDATE rule_sets SET status = 'rejected' WHERE id = {rule_set_id} AND status = 'proposed'")
            .update()
            .await?;

        return Ok(Settled::Rejected);
    }

    let now = laravel::now().timestamp();
    let starts_in_future = db::query!("SELECT effective_from >= {now} FROM rule_sets WHERE id = {rule_set_id}")
        .scalar::<bool>()
        .await?
        .unwrap_or(false);
    if !starts_in_future {
        return Ok(Settled::Refused("a rule set cannot take effect in the past".into()));
    }

    db::query!("SELECT pg_advisory_xact_lock(hashtext('rule_sets'))")
        .statement()
        .await?;
    let version: i32 = db::query!("SELECT coalesce(max(version), 0) + 1 FROM rule_sets")
        .scalar::<i32>()
        .await?
        .unwrap_or(1);

    db::query!("UPDATE rule_sets SET status = 'published', version = {version} WHERE id = {rule_set_id}")
        .update()
        .await?;

    let row = db::query!(
        "SELECT gazette_ref, to_char(effective_from AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS effective_from
         FROM rule_sets WHERE id = {rule_set_id}"
    )
    .select_one()
    .await?
    .expect("the rule set exists");
    let values = db::query!("SELECT key, value FROM rule_parameters WHERE rule_set_id = {rule_set_id}")
        .select()
        .await?
        .iter()
        .map(|row| Ok((row.try_get::<String>("key")?, row.try_get::<f64>("value")?)))
        .collect::<laravel::Result<BTreeMap<_, _>>>()?;

    downstream::publish(LandEvent::RuleSetPublished(RuleSetPublication {
        version: version as u32,
        effective_from: row.try_get("effective_from")?,
        gazette_ref: Some(row.try_get("gazette_ref")?),
        values,
    }))
    .await?;

    Ok(Settled::Published)
}
