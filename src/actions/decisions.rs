//! The two-person rule (BR-GEN-03): every decision is proposed by one officer and settled by
//! another, who holds the approving role there, has declared no conflict, and gives reasons.

use laravel::db;
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::actions::rule_sets::{self, Settled};
use crate::actions::{access, case_types, cases, coi, zoning};
use crate::models::User;
use crate::support::actor::Actor;

pub const PUBLISH_RULE_SET: &str = "rule_set.publish";
pub const ADOPT_ZONING_PLAN: &str = "zoning_plan.adopt";

#[derive(Debug, Clone, PartialEq)]
pub enum Proposed {
    Opened(String),
    Refused(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decided {
    Approved,
    Rejected,
    Refused(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Decision {
    pub id: String,
    pub action: String,
    pub subject_ref: String,
    pub jurisdiction_path: Option<String>,
    pub proposed_by: i64,
    pub proposal_reasons: String,
    pub decided_by: Option<i64>,
    pub outcome: Option<String>,
    pub reasons: Option<String>,
    pub rule_set_version: Option<i32>,
}

/// Which roles may propose and which may approve each kind of decision.
async fn roles(action: &str) -> laravel::Result<Option<(Vec<String>, Vec<String>)>> {
    let fixed = |proposers: &str, approvers: &str| Some((vec![proposers.to_string()], vec![approvers.to_string()]));

    match action {
        PUBLISH_RULE_SET => Ok(fixed("LC", "LC")),
        ADOPT_ZONING_PLAN => Ok(fixed("SMA", "SMA")),
        _ => cases::decision_roles(action).await,
    }
}

pub async fn propose(
    proposer: &User,
    actor: &Actor,
    action: &str,
    subject_ref: &str,
    jurisdiction_path: Option<&str>,
    reasons: &str,
) -> laravel::Result<Proposed> {
    let Some((proposers, _)) = roles(action).await? else {
        return Ok(Proposed::Refused(format!("`{action}` is not a decision type")));
    };
    if !access::holds(proposer.id, &case_types::roles(&proposers), jurisdiction_path).await? {
        return Ok(Proposed::Refused(
            "you do not hold a role that may propose this here".into(),
        ));
    }
    if coi::is_conflicted(proposer.id, subject_ref).await? {
        return Ok(Proposed::Refused(
            "you declared a conflict of interest on this case".into(),
        ));
    }

    let id = laravel::str::uuid().to_string();
    let (proposed_by, now) = (proposer.id as i64, laravel::now().timestamp());

    db::query!(
        "INSERT INTO decisions (id, action, subject_ref, jurisdiction_path, proposed_by, proposed_at, proposal_reasons)
         VALUES (CAST({id} AS uuid), {action}, {subject_ref}, {jurisdiction_path}, {proposed_by}, {now}, {reasons})"
    )
    .insert()
    .await?;

    let after = serde_json::json!({ "action": action, "subject": subject_ref, "jurisdiction": jurisdiction_path });
    audit::record(
        actor,
        Change {
            entity_type: "decision",
            entity_id: &id,
            action: "proposed",
            before: None,
            after: Some(&after),
            reason: Some(reasons),
        },
    )
    .await?;

    Ok(Proposed::Opened(id))
}

/// Settles a proposed decision, recording the deciding officer, reasons, this tier's time and the
/// rule set version in force (BR-GEN-02, BR-GEN-07).
pub async fn decide(
    approver: &User,
    actor: &Actor,
    decision_id: &str,
    approve: bool,
    reasons: &str,
) -> laravel::Result<Decided> {
    let Some(decision) = find(decision_id).await? else {
        return Ok(Decided::Refused("there is no such decision".into()));
    };
    if let Some(refusal) = refusal(approver, &decision, reasons).await? {
        return Ok(Decided::Refused(refusal));
    }

    db::transaction(async |_| {
        db::query!("SELECT 1 FROM decisions WHERE id = CAST({decision_id} AS uuid) FOR UPDATE")
            .select()
            .await?;
        if find(decision_id)
            .await?
            .is_some_and(|current| current.outcome.is_some())
        {
            return Ok(Decided::Refused("this decision has already been made".into()));
        }

        if let Some(refused) = apply(&decision, approver, approve).await? {
            return Ok(Decided::Refused(refused));
        }

        let rule_set_version = rule_sets::current().await?.version as i32;
        let (decided_by, now) = (approver.id as i64, laravel::now().timestamp());
        let outcome = if approve { "approved" } else { "rejected" };

        db::query!(
            "UPDATE decisions SET decided_by = {decided_by}, decided_at = {now}, outcome = {outcome},
                 reasons = {reasons}, rule_set_version = {rule_set_version}
             WHERE id = CAST({decision_id} AS uuid)"
        )
        .update()
        .await?;

        let after = serde_json::json!({ "outcome": outcome, "rule_set_version": rule_set_version });
        audit::record(
            actor,
            Change {
                entity_type: "decision",
                entity_id: decision_id,
                action: outcome,
                before: None,
                after: Some(&after),
                reason: Some(reasons),
            },
        )
        .await?;

        let (subject_type, subject_id) = decision
            .subject_ref
            .split_once(':')
            .unwrap_or(("case", &decision.subject_ref));
        crate::actions::downstream::publish(ladm_domain::LandEvent::DecisionRecorded(ladm_domain::DecisionNotice {
            decision_id: decision.id.clone(),
            kind: decision.action.clone(),
            subject_type: subject_type.to_string(),
            subject_id: subject_id.to_string(),
            outcome: outcome.to_string(),
            decided_at: now.to_string(),
        }))
        .await?;

        Ok(if approve { Decided::Approved } else { Decided::Rejected })
    })
    .await
}

pub async fn find(decision_id: &str) -> laravel::Result<Option<Decision>> {
    if laravel::str::Uuid::parse_str(decision_id).is_err() {
        return Ok(None);
    }

    db::query!(
        "SELECT id::text AS id, action, subject_ref, jurisdiction_path, proposed_by, proposal_reasons,
                decided_by, outcome, reasons, rule_set_version
         FROM decisions WHERE id = CAST({decision_id} AS uuid)"
    )
    .select_one_as()
    .await
}

async fn refusal(approver: &User, decision: &Decision, reasons: &str) -> laravel::Result<Option<String>> {
    let Some((_, approvers)) = roles(&decision.action).await? else {
        return Ok(Some("this decision type is not known".into()));
    };

    let refusal = if decision.outcome.is_some() {
        Some("this decision has already been made")
    } else if decision.proposed_by == approver.id as i64 {
        Some("the officer who proposed a decision cannot also decide it")
    } else if coi::is_conflicted(approver.id, &decision.subject_ref).await? {
        Some("you declared a conflict of interest on this case")
    } else if !access::holds(
        approver.id,
        &case_types::roles(&approvers),
        decision.jurisdiction_path.as_deref(),
    )
    .await?
    {
        Some("you do not hold a role that may decide this here")
    } else if reasons.trim().is_empty() {
        Some("a decision needs reasons")
    } else {
        None
    };

    Ok(refusal.map(String::from))
}

/// Carries out what the decision decides; returns why it cannot, if it cannot.
async fn apply(decision: &Decision, approver: &User, approve: bool) -> laravel::Result<Option<String>> {
    match decision.action.as_str() {
        PUBLISH_RULE_SET => {
            let rule_set_id: i64 = decision
                .subject_ref
                .strip_prefix("rule_set:")
                .and_then(|id| id.parse().ok())
                .ok_or_else(|| laravel::Error::msg("malformed rule set reference"))?;

            Ok(match rule_sets::settle(rule_set_id, approve).await? {
                Settled::Published | Settled::Rejected => None,
                Settled::Refused(reason) => Some(reason),
            })
        }
        action if action.starts_with(cases::DECISION_PREFIX) => {
            cases::settle(&decision.subject_ref, approver, approve).await
        }
        ADOPT_ZONING_PLAN => {
            let plan_id = decision
                .subject_ref
                .strip_prefix("zoning_plan:")
                .ok_or_else(|| laravel::Error::msg("malformed zoning plan reference"))?;

            Ok(match zoning::settle(plan_id, approve).await? {
                zoning::Settled::Adopted | zoning::Settled::Rejected => None,
                zoning::Settled::Refused(reason) => Some(reason),
            })
        }
        _ => Ok(Some("this decision type is not known".into())),
    }
}
