//! The generic case (B5.1): a case of some type moves through its steps, each held by an assignee
//! against a deadline, and closes only on a decision that a second officer confirms (BR-GEN-03),
//! with neither officer conflicted (BR-GEN-04) and the rule set version recorded (BR-GEN-07).

use ladm_domain::jurisdiction_covers;
use laravel::db;
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::actions::case_types::{self, CaseType, StepDefinition, Subject, roles};
use crate::actions::decisions::{self, Proposed};
use crate::actions::{access, coi, rule_sets};
use crate::models::User;
use crate::support::actor::Actor;

/// Decisions on a case are named `case.<type>`, so the decision rules find the case type's roles.
pub const DECISION_PREFIX: &str = "case.";

pub const OUTCOMES: [&str; 2] = ["granted", "refused"];

#[derive(Debug, Clone, PartialEq)]
pub enum Acted {
    Done(String),
    Refused(String),
}

pub struct NewCase<'a> {
    pub case_type: &'a str,
    pub jurisdiction_path: &'a str,
    pub parcel_id: Option<&'a str>,
    pub applicant_ref: Option<&'a str>,
    pub summary: &'a str,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Case {
    pub id: String,
    pub number: String,
    pub case_type: String,
    pub case_type_version: i32,
    pub jurisdiction_path: String,
    pub parcel_id: Option<String>,
    pub applicant_ref: Option<String>,
    pub summary: String,
    pub status: String,
    pub current_step: String,
    pub assignee_id: Option<i64>,
    pub assignee_name: Option<String>,
    pub due_at: String,
    pub overdue: bool,
    pub rule_set_version: i32,
    pub opened_by_name: String,
    pub opened_at: String,
    pub proposed_outcome: Option<String>,
    pub decision_id: Option<String>,
    pub proposed_by: Option<i64>,
    pub proposed_by_name: Option<String>,
    pub proposal_reasons: Option<String>,
    pub decision: Option<String>,
    pub decided_by_name: Option<String>,
    pub decided_at: Option<String>,
    pub reasons: Option<String>,
    pub decision_rule_set_version: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Step {
    pub step: String,
    pub assignee_name: Option<String>,
    pub entered_at: String,
    pub due_at: String,
    pub completed_by_name: Option<String>,
    pub completed_at: Option<String>,
    pub note: Option<String>,
    pub guard_outcomes: Option<String>,
    pub rule_set_version: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Candidate {
    pub id: i64,
    pub name: String,
}

/// The case type version a case follows.
pub async fn case_type(case: &Case) -> laravel::Result<CaseType> {
    Ok(case_types::find(&case.case_type, case.case_type_version)
        .await?
        .expect("a case's type version exists"))
}

/// The proposing and confirming roles of a case decision, for the two-person rule.
pub async fn decision_roles(action: &str) -> laravel::Result<Option<(Vec<String>, Vec<String>)>> {
    let Some(code) = action.strip_prefix(DECISION_PREFIX) else {
        return Ok(None);
    };

    Ok(case_types::latest(code)
        .await?
        .map(|case_type| (case_type.officers, case_type.approvers)))
}

pub async fn open(officer: &User, actor: &Actor, case: NewCase<'_>) -> laravel::Result<Acted> {
    let Some(case_type) = case_types::latest(case.case_type).await? else {
        return Ok(Acted::Refused("there is no such case type".into()));
    };
    let jurisdiction = case.jurisdiction_path;
    let unit_exists = db::query!("SELECT EXISTS (SELECT 1 FROM admin_units WHERE path = {jurisdiction})")
        .scalar::<bool>()
        .await?;
    if !unit_exists.unwrap_or(false) {
        return Ok(Acted::Refused("there is no such administrative unit".into()));
    }
    if !access::holds(officer.id, &roles(&case_type.officers), Some(jurisdiction)).await? {
        return Ok(Acted::Refused(
            "you do not hold a role that may open this case here".into(),
        ));
    }
    if let Some(parcel) = case.parcel_id {
        let known = laravel::str::Uuid::parse_str(parcel).is_ok()
            && db::query!("SELECT EXISTS (SELECT 1 FROM parcels WHERE id = CAST({parcel} AS uuid))")
                .scalar::<bool>()
                .await?
                .unwrap_or(false);
        if !known {
            return Ok(Acted::Refused("there is no such parcel".into()));
        }
    }

    let rule_set_version = rule_sets::current().await?.version as i32;

    db::transaction(async |_| {
        let (id, now, opened_by) = (laravel::str::uuid().to_string(), laravel::now().timestamp(), officer.id as i64);
        let first_step = case_type.first_step().step.as_str();
        let days = case_type.first_step().deadline_days;
        let type_version = case_type.version;
        let serial = db::query!(
            "SELECT to_char(CAST({now} AS timestamptz) AT TIME ZONE 'UTC', 'YYYY') || '-'
                    || lpad(nextval('case_numbers')::text, 5, '0')"
        )
        .scalar::<String>()
        .await?
        .expect("case serial");
        let number = format!("{}-{serial}", actor.office_id.to_uppercase());
        let (case_type_code, parcel_id, applicant_ref, summary) =
            (case_type.code.as_str(), case.parcel_id, case.applicant_ref, case.summary);

        db::query!(
            "INSERT INTO cases (id, number, case_type, case_type_version, jurisdiction_path, parcel_id, applicant_ref,
                                summary, current_step, due_at, rule_set_version, opened_by, opened_at)
             VALUES (CAST({id} AS uuid), {number}, {case_type_code}, {type_version}, {jurisdiction},
                     CAST({parcel_id} AS uuid),
                     {applicant_ref}, {summary}, {first_step}, CAST({now} AS timestamptz) + make_interval(days => {days}),
                     {rule_set_version}, {opened_by}, {now})"
        )
        .insert()
        .await?;
        enter_step(&id, first_step, None, days).await?;

        let after = serde_json::json!({
            "number": number, "type": case_type.code, "type_version": case_type.version, "jurisdiction": jurisdiction,
            "parcel": parcel_id, "applicant": applicant_ref, "rule_set_version": rule_set_version,
        });
        record(actor, &number, "opened", after, Some(summary)).await?;

        Ok(Acted::Done(number))
    })
    .await
}

pub async fn find(number: &str) -> laravel::Result<Option<Case>> {
    let now = laravel::now().timestamp();

    db::query!(
        "SELECT c.id::text AS id, c.number, c.case_type, c.case_type_version, c.jurisdiction_path, c.parcel_id::text AS parcel_id,
                c.applicant_ref, c.summary, c.status, c.current_step, c.assignee_id, assignee.name AS assignee_name,
                to_char(c.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at,
                (c.status = 'open' AND c.due_at < {now}) AS overdue,
                c.rule_set_version, opener.name AS opened_by_name,
                to_char(c.opened_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS opened_at,
                c.proposed_outcome, c.decision_id::text AS decision_id, d.proposed_by, proposer.name AS proposed_by_name,
                d.proposal_reasons, c.decision, decider.name AS decided_by_name,
                to_char(d.decided_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS decided_at,
                d.reasons, d.rule_set_version AS decision_rule_set_version
         FROM cases c
         JOIN users opener ON opener.id = c.opened_by
         LEFT JOIN users assignee ON assignee.id = c.assignee_id
         LEFT JOIN decisions d ON d.id = c.decision_id
         LEFT JOIN users proposer ON proposer.id = d.proposed_by
         LEFT JOIN users decider ON decider.id = d.decided_by
         WHERE c.number = {number}"
    )
    .select_one_as()
    .await
}

/// Cases within any jurisdiction the officer holds a role in, open ones first by deadline.
pub async fn visible_to(user: &User) -> laravel::Result<Vec<Case>> {
    let held = access::assignments(user.id).await?;

    let numbers: Vec<(String, String)> = db::query!(
        "SELECT number, jurisdiction_path FROM cases
         ORDER BY status = 'closed', due_at, number LIMIT 500"
    )
    .select()
    .await?
    .iter()
    .map(|row| Ok((row.try_get("number")?, row.try_get("jurisdiction_path")?)))
    .collect::<laravel::Result<_>>()?;

    let mut cases = Vec::new();
    for (number, jurisdiction) in numbers {
        if covers(&held, &jurisdiction)
            && let Some(case) = find(&number).await?
        {
            cases.push(case);
        }
    }

    Ok(cases)
}

pub async fn can_read(user: &User, case: &Case) -> laravel::Result<bool> {
    Ok(covers(&access::assignments(user.id).await?, &case.jurisdiction_path))
}

/// Administrators hold no business role, so they read no case; others only within their jurisdiction (BR-GEN-05).
fn covers(held: &[access::Assignment], jurisdiction: &str) -> bool {
    held.iter().any(|assignment| {
        assignment.role_code != "ADM" && jurisdiction_covers(assignment.jurisdiction_path.as_deref(), jurisdiction)
    })
}

/// An officer of the case type's roles there who has not declared a conflict on it.
pub async fn works_on(user: &User, case: &Case) -> laravel::Result<bool> {
    let case_type = case_type(case).await?;

    Ok(
        access::holds(user.id, &roles(&case_type.officers), Some(&case.jurisdiction_path)).await?
            && !coi::is_conflicted(user.id, &case.number).await?,
    )
}

pub async fn steps(case: &Case) -> laravel::Result<Vec<Step>> {
    let case_id = &case.id;

    db::query!(
        "SELECT s.step, assignee.name AS assignee_name, completer.name AS completed_by_name, s.note,
                to_char(s.entered_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS entered_at,
                to_char(s.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at,
                to_char(s.completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS completed_at,
                s.guard_outcomes::text AS guard_outcomes, s.rule_set_version
         FROM case_steps s
         LEFT JOIN users assignee ON assignee.id = s.assignee_id
         LEFT JOIN users completer ON completer.id = s.completed_by
         WHERE s.case_id = CAST({case_id} AS uuid) ORDER BY s.id"
    )
    .select_as()
    .await
}

/// Officers who could hold the case: case officers or approvers there, not conflicted on it.
pub async fn candidates(case: &Case) -> laravel::Result<Vec<Candidate>> {
    let case_type = case_type(case).await?;
    let users: Vec<Candidate> = db::query!(
        "SELECT DISTINCT u.id, u.name FROM users u JOIN role_assignments a ON a.user_id = u.id
         WHERE a.revoked_at IS NULL AND u.disabled_at IS NULL ORDER BY u.name, u.id"
    )
    .select_as()
    .await?;

    let mut eligible = Vec::new();
    for user in users {
        if may_hold(user.id as u64, &case_type, case).await? {
            eligible.push(user);
        }
    }

    Ok(eligible)
}

pub async fn assign(officer: &User, actor: &Actor, number: &str, assignee_id: u64) -> laravel::Result<Acted> {
    let Some(case) = find(number).await? else {
        return Ok(Acted::Refused("there is no such case".into()));
    };
    let case_type = case_type(&case).await?;
    if case.status != "open" {
        return Ok(Acted::Refused("this case is closed".into()));
    }
    if !works_on(officer, &case).await? {
        return Ok(Acted::Refused("you may not work on this case".into()));
    }
    if !may_hold(assignee_id, &case_type, &case).await? {
        return Ok(Acted::Refused(
            "the officer does not hold a role for this case here, or declared a conflict on it".into(),
        ));
    }

    db::transaction(async |_| {
        let (case_id, assignee) = (&case.id, assignee_id as i64);
        db::query!("UPDATE cases SET assignee_id = {assignee} WHERE id = CAST({case_id} AS uuid)")
            .update()
            .await?;
        db::query!(
            "UPDATE case_steps SET assignee_id = {assignee}
             WHERE case_id = CAST({case_id} AS uuid) AND completed_at IS NULL"
        )
        .update()
        .await?;

        let after = serde_json::json!({ "assignee": assignee_id, "step": case.current_step });
        record(actor, number, "assigned", after, None).await?;

        Ok(Acted::Done(case.current_step.clone()))
    })
    .await
}

/// Completes the current step and moves the case to the next; the last step closes only by decision.
pub async fn advance(officer: &User, actor: &Actor, number: &str, note: &str) -> laravel::Result<Acted> {
    let Some(case) = find(number).await? else {
        return Ok(Acted::Refused("there is no such case".into()));
    };
    let case_type = case_type(&case).await?;
    let current = case_type
        .step(&case.current_step)
        .expect("the case's step is in its type");
    if let Some(refusal) = step_refusal(officer, &case, current).await? {
        return Ok(Acted::Refused(refusal));
    }
    let Some(next) = case_type.step_after(&case.current_step) else {
        return Ok(Acted::Refused("the last step closes only with a decision".into()));
    };
    if let Some(refusal) = guard_refusal(officer, &case, current).await? {
        return Ok(Acted::Refused(refusal));
    }
    let next = next.step.as_str();
    let days = case_type.step(next).expect("next step").deadline_days;

    db::transaction(async |_| {
        let case_id = &case.id;
        let current = db::query!(
            "SELECT current_step FROM cases WHERE id = CAST({case_id} AS uuid) AND status = 'open' FOR UPDATE"
        )
        .scalar::<String>()
        .await?;
        if current.as_deref() != Some(case.current_step.as_str()) {
            return Ok(Acted::Refused("the case has moved on; reload it".into()));
        }

        complete_step(case_id, officer.id, Some(note)).await?;
        let assignee = case.assignee_id;
        let now = laravel::now().timestamp();
        db::query!(
            "UPDATE cases SET current_step = {next}, due_at = CAST({now} AS timestamptz) + make_interval(days => {days})
             WHERE id = CAST({case_id} AS uuid)"
        )
        .update()
        .await?;
        enter_step(case_id, next, assignee, days).await?;

        let after = serde_json::json!({ "from": case.current_step, "to": next });
        record(actor, number, "step_completed", after, Some(note)).await?;

        Ok(Acted::Done(next.to_string()))
    })
    .await
}

/// Proposes the case's outcome at its last step; a second officer confirms it (BR-GEN-03).
pub async fn propose(
    officer: &User,
    actor: &Actor,
    number: &str,
    outcome: &str,
    reasons: &str,
) -> laravel::Result<Acted> {
    let Some(case) = find(number).await? else {
        return Ok(Acted::Refused("there is no such case".into()));
    };
    let case_type = case_type(&case).await?;
    let current = case_type
        .step(&case.current_step)
        .expect("the case's step is in its type");
    if !OUTCOMES.contains(&outcome) {
        return Ok(Acted::Refused("choose to grant or refuse".into()));
    }
    if let Some(refusal) = step_refusal(officer, &case, current).await? {
        return Ok(Acted::Refused(refusal));
    }
    if !case_type.is_last(&case.current_step) {
        return Ok(Acted::Refused("the case has not reached its decision step".into()));
    }
    if case.decision_id.is_some() {
        return Ok(Acted::Refused(
            "a decision on this case is already awaiting confirmation".into(),
        ));
    }
    if let Some(refusal) = guard_refusal(officer, &case, current).await? {
        return Ok(Acted::Refused(refusal));
    }

    db::transaction(async |_| {
        let case_id = &case.id;
        let pending =
            db::query!("SELECT decision_id IS NOT NULL FROM cases WHERE id = CAST({case_id} AS uuid) FOR UPDATE")
                .scalar::<bool>()
                .await?;
        if pending != Some(false) {
            return Ok(Acted::Refused(
                "a decision on this case is already awaiting confirmation".into(),
            ));
        }

        let action = format!("{DECISION_PREFIX}{}", case_type.code);
        let decision_id =
            match decisions::propose(officer, actor, &action, number, Some(&case.jurisdiction_path), reasons).await? {
                Proposed::Opened(decision_id) => decision_id,
                Proposed::Refused(reason) => return Ok(Acted::Refused(reason)),
            };
        db::query!(
            "UPDATE cases SET proposed_outcome = {outcome}, decision_id = CAST({decision_id} AS uuid)
             WHERE id = CAST({case_id} AS uuid)"
        )
        .update()
        .await?;

        let after = serde_json::json!({ "outcome": outcome, "decision": decision_id });
        record(actor, number, "decision_proposed", after, Some(reasons)).await?;

        Ok(Acted::Done(decision_id))
    })
    .await
}

/// Carries out a confirmed or rejected case decision: confirmed closes the case with the proposed
/// outcome; rejected leaves it at its decision step for a fresh proposal.
pub async fn settle(number: &str, approver: &User, approve: bool) -> laravel::Result<Option<String>> {
    let Some(row) = db::query!("SELECT id::text AS id, status FROM cases WHERE number = {number} FOR UPDATE")
        .select_one()
        .await?
    else {
        return Ok(Some("there is no such case".into()));
    };
    let (case_id, status): (String, String) = (row.try_get("id")?, row.try_get("status")?);
    if status != "open" {
        return Ok(Some("this case is closed".into()));
    }

    if approve {
        let now = laravel::now().timestamp();
        complete_step(&case_id, approver.id, None).await?;
        db::query!(
            "UPDATE cases SET status = 'closed', decision = proposed_outcome, closed_at = {now}
             WHERE id = CAST({case_id} AS uuid)"
        )
        .update()
        .await?;
    } else {
        db::query!("UPDATE cases SET proposed_outcome = NULL, decision_id = NULL WHERE id = CAST({case_id} AS uuid)")
            .update()
            .await?;
    }

    Ok(None)
}

async fn step_refusal(officer: &User, case: &Case, step: &StepDefinition) -> laravel::Result<Option<String>> {
    let refusal = if case.status != "open" {
        Some("this case is closed")
    } else if !works_on(officer, case).await? {
        Some("you may not work on this case")
    } else if case.assignee_id.is_some_and(|assignee| assignee != officer.id as i64) {
        Some("only the officer holding the case may complete its step")
    } else if !access::holds(officer.id, &roles(&step.roles), Some(&case.jurisdiction_path)).await? {
        Some("you do not hold a role that may close this step")
    } else {
        None
    };

    Ok(refusal.map(String::from))
}

/// Runs the step's land-rules guards, recording their outcomes on the step; the first failure refuses it.
async fn guard_refusal(officer: &User, case: &Case, step: &StepDefinition) -> laravel::Result<Option<String>> {
    let subject = Subject {
        case_id: &case.id,
        number: &case.number,
        parcel_id: case.parcel_id.as_deref(),
    };

    Ok(case_types::check(step, &subject, officer.id).await?.refusal())
}

async fn may_hold(user_id: u64, case_type: &CaseType, case: &Case) -> laravel::Result<bool> {
    Ok(
        access::holds(user_id, &case_type.case_roles(), Some(&case.jurisdiction_path)).await?
            && !coi::is_conflicted(user_id, &case.number).await?,
    )
}

async fn enter_step(case_id: &str, step: &str, assignee: Option<i64>, days: i32) -> laravel::Result<()> {
    let now = laravel::now().timestamp();

    db::query!(
        "INSERT INTO case_steps (case_id, step, assignee_id, entered_at, due_at)
         VALUES (CAST({case_id} AS uuid), {step}, {assignee}, {now},
                 CAST({now} AS timestamptz) + make_interval(days => {days}))"
    )
    .insert()
    .await?;

    Ok(())
}

async fn complete_step(case_id: &str, officer_id: u64, note: Option<&str>) -> laravel::Result<()> {
    let (completed_by, now) = (officer_id as i64, laravel::now().timestamp());

    db::query!(
        "UPDATE case_steps SET completed_by = {completed_by}, completed_at = {now}, note = {note}
         WHERE case_id = CAST({case_id} AS uuid) AND completed_at IS NULL"
    )
    .update()
    .await?;

    Ok(())
}

async fn record(
    actor: &Actor,
    number: &str,
    action: &str,
    after: serde_json::Value,
    reason: Option<&str>,
) -> laravel::Result<()> {
    audit::record(
        actor,
        Change {
            entity_type: "case",
            entity_id: number,
            action,
            before: None,
            after: Some(&after),
            reason,
        },
    )
    .await
}
