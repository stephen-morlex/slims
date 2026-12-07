//! The deadline engine (B5.6): statutory periods on a case, reminders before any deadline falls due,
//! and escalation when a duty or step deadline is missed (BR-DL-01 to BR-DL-10).

use ladm_domain::jurisdiction_covers;
use laravel::db;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::actions::case_types::{self, roles};
use crate::actions::cases::{self, Acted, Case};
use crate::actions::{coi, rule_sets};
use crate::models::User;
use crate::support::actor::Actor;

/// A window must pass before the case goes on; a duty is something the office must do in time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Window,
    Duty,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Days,
    Months,
}

/// A statutory period whose length a rule set sets under `parameter` (BR-GEN-08).
#[derive(Debug, Serialize)]
pub struct Period {
    pub code: &'static str,
    pub kind: Kind,
    pub unit: Unit,
    pub parameter: &'static str,
    pub default: i32,
    pub section: &'static str,
}

pub static PERIODS: [Period; 9] = [
    Period {
        code: "public_display",
        kind: Kind::Window,
        unit: Unit::Days,
        parameter: "period_public_display_days",
        default: 30,
        section: "s.53–59",
    },
    Period {
        code: "allocation_notice",
        kind: Kind::Window,
        unit: Unit::Days,
        parameter: "period_allocation_notice_days",
        default: 30,
        section: "s.41",
    },
    Period {
        code: "consultation_notice",
        kind: Kind::Window,
        unit: Unit::Days,
        parameter: "period_consultation_notice_days",
        default: 7,
        section: "s.41",
    },
    Period {
        code: "occupant_notice",
        kind: Kind::Window,
        unit: Unit::Days,
        parameter: "period_occupant_notice_days",
        default: 7,
        section: "s.84–89",
    },
    Period {
        code: "written_notice",
        kind: Kind::Window,
        unit: Unit::Months,
        parameter: "period_written_notice_months",
        default: 1,
        section: "s.84–89",
    },
    Period {
        code: "lease_remedy",
        kind: Kind::Window,
        unit: Unit::Days,
        parameter: "period_lease_remedy_days",
        default: 30,
        section: "s.24–26",
    },
    Period {
        code: "appeal",
        kind: Kind::Window,
        unit: Unit::Months,
        parameter: "period_appeal_months",
        default: 12,
        section: "s.44–51",
    },
    Period {
        code: "irregular_allocation",
        kind: Kind::Duty,
        unit: Unit::Months,
        parameter: "period_irregular_allocation_months",
        default: 12,
        section: "s.90",
    },
    Period {
        code: "compensation_payment",
        kind: Kind::Duty,
        unit: Unit::Days,
        parameter: "period_compensation_payment_days",
        default: 60,
        section: "s.77",
    },
];

/// A statutory deadline on a case, with its state now: `running`, `due_soon`, `closed`,
/// `breached`, `escalated` or `met`.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Deadline {
    pub id: i64,
    pub period: String,
    pub kind: String,
    pub starts_at: String,
    pub due_at: String,
    pub rule_set_version: i32,
    pub started_by_name: Option<String>,
    pub met_by_name: Option<String>,
    pub met_at: Option<String>,
    pub met_note: Option<String>,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Alert {
    pub id: i64,
    pub kind: String,
    pub subject: String,
    pub on_step: bool,
    pub number: String,
    pub due_at: String,
    pub created_at: String,
    pub read_at: Option<String>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Swept {
    pub reminders: usize,
    pub closings: usize,
    pub breaches: usize,
    pub escalations: usize,
}

/// A step or statutory deadline claimed by one phase of the sweep.
#[derive(Debug, Clone, db::FromRow)]
struct Due {
    step_id: Option<i64>,
    deadline_id: Option<i64>,
    number: String,
    case_id: String,
    case_type: String,
    case_type_version: i32,
    jurisdiction_path: String,
    assignee_id: Option<i64>,
    subject: String,
    due_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Audience {
    Holder,
    Supervisors,
    Above,
}

pub fn period(code: &str) -> Option<&'static Period> {
    PERIODS.iter().find(|period| period.code == code)
}

/// Starts a statutory deadline on a case from the date the period began (BR-DL-01 to BR-DL-03).
pub async fn start(officer: &User, actor: &Actor, number: &str, code: &str, began_on: &str) -> laravel::Result<Acted> {
    let Some(case) = cases::find(number).await? else {
        return Ok(Acted::Refused("there is no such case".into()));
    };
    let Some(period) = period(code) else {
        return Ok(Acted::Refused("there is no such period".into()));
    };
    let Ok(began) = began_on.parse::<Date>() else {
        return Ok(Acted::Refused("give the date the period began".into()));
    };
    if began > laravel::time::today() {
        return Ok(Acted::Refused("a period cannot begin in the future".into()));
    }
    if let Some(refusal) = work_refusal(officer, &case).await? {
        return Ok(Acted::Refused(refusal));
    }

    let rules = rule_sets::current().await?;
    let (length, rule_set_version) = (
        rules.period(period.parameter).unwrap_or(period.default),
        rules.version as i32,
    );
    let (days, months) = match period.unit {
        Unit::Days => (length, 0),
        Unit::Months => (0, length),
    };

    db::transaction(async |_| {
        let (case_id, kind, now, started_by) = (&case.id, kind_name(period.kind), laravel::now().timestamp(), officer.id as i64);
        let began = began.to_string();
        db::query!("SELECT id FROM cases WHERE id = CAST({case_id} AS uuid) FOR UPDATE")
            .select_one()
            .await?;
        if is_running(case_id, code).await? {
            return Ok(Acted::Refused("this period is already running on the case".into()));
        }

        let id = db::query!(
            "INSERT INTO case_deadlines (case_id, period, kind, starts_at, due_at, rule_set_version, started_by, created_at)
             VALUES (CAST({case_id} AS uuid), {code}, {kind}, CAST({began} AS date) AT TIME ZONE 'UTC',
                     (CAST({began} AS date) AT TIME ZONE 'UTC') + make_interval(months => {months}, days => {days}),
                     {rule_set_version}, {started_by}, {now})
             RETURNING id"
        )
        .insert_returning_id()
        .await?
        .expect("deadline id");

        let after = serde_json::json!({
            "deadline": id, "period": code, "began": began, "length": length,
            "unit": period.unit, "rule_set_version": rule_set_version,
        });
        record(actor, number, "deadline_started", after, None).await?;

        Ok(Acted::Done(id.to_string()))
    })
    .await
}

/// Marks a duty met; a window only runs out (BR-DL-04).
pub async fn meet(officer: &User, actor: &Actor, number: &str, deadline_id: i64, note: &str) -> laravel::Result<Acted> {
    let Some(case) = cases::find(number).await? else {
        return Ok(Acted::Refused("there is no such case".into()));
    };
    if let Some(refusal) = work_refusal(officer, &case).await? {
        return Ok(Acted::Refused(refusal));
    }

    db::transaction(async |_| {
        let (case_id, now, met_by) = (&case.id, laravel::now().timestamp(), officer.id as i64);
        let Some(row) = db::query!(
            "SELECT period, kind, met_at IS NOT NULL AS met FROM case_deadlines
             WHERE id = {deadline_id} AND case_id = CAST({case_id} AS uuid) FOR UPDATE"
        )
        .select_one()
        .await?
        else {
            return Ok(Acted::Refused("there is no such deadline on this case".into()));
        };
        let (period, kind, met): (String, String, bool) =
            (row.try_get("period")?, row.try_get("kind")?, row.try_get("met")?);
        if kind != "duty" {
            return Ok(Acted::Refused("a window cannot be ended early; it runs out".into()));
        }
        if met {
            return Ok(Acted::Refused("this deadline is already met".into()));
        }

        db::query!(
            "UPDATE case_deadlines SET met_at = {now}, met_by = {met_by}, met_note = {note} WHERE id = {deadline_id}"
        )
        .update()
        .await?;

        let after = serde_json::json!({ "deadline": deadline_id, "period": period });
        record(actor, number, "deadline_met", after, Some(note)).await?;

        Ok(Acted::Done(period))
    })
    .await
}

/// Whether the period is running on the case: a window not yet out, or a duty not yet met.
pub async fn is_running(case_id: &str, code: &str) -> laravel::Result<bool> {
    let now = laravel::now().timestamp();

    Ok(db::query!(
        "SELECT EXISTS (
            SELECT 1 FROM case_deadlines
            WHERE case_id = CAST({case_id} AS uuid) AND period = {code} AND met_at IS NULL
              AND (kind = 'duty' OR due_at > {now}))"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

pub async fn for_case(case: &Case) -> laravel::Result<Vec<Deadline>> {
    let (case_id, now) = (&case.id, laravel::now().timestamp());
    let reminder_days = rule_sets::current().await?.deadline_reminder_days();

    db::query!(
        "SELECT d.id, d.period, d.kind, d.rule_set_version, d.met_note,
                starter.name AS started_by_name, meeter.name AS met_by_name,
                to_char(d.starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS starts_at,
                to_char(d.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at,
                to_char(d.met_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS met_at,
                CASE
                    WHEN d.met_at IS NOT NULL THEN 'met'
                    WHEN d.escalated_at IS NOT NULL THEN 'escalated'
                    WHEN d.kind = 'duty' AND d.due_at <= {now} THEN 'breached'
                    WHEN d.kind = 'window' AND d.due_at <= {now} THEN 'closed'
                    WHEN d.due_at <= CAST({now} AS timestamptz) + make_interval(days => {reminder_days}) THEN 'due_soon'
                    ELSE 'running'
                END AS state
         FROM case_deadlines d
         LEFT JOIN users starter ON starter.id = d.started_by
         LEFT JOIN users meeter ON meeter.id = d.met_by
         WHERE d.case_id = CAST({case_id} AS uuid)
         ORDER BY d.met_at IS NOT NULL, d.due_at, d.id"
    )
    .select_as()
    .await
}

/// Reminds, closes, breaches and escalates every deadline that has reached its time. Each phase
/// claims its rows by stamping them, so a repeated or concurrent sweep alerts once (BR-DL-10).
pub async fn sweep() -> laravel::Result<Swept> {
    let rules = rule_sets::current().await?;
    let (reminder_days, escalation_days) = (rules.deadline_reminder_days(), rules.deadline_escalation_days());
    let now = laravel::now().timestamp();
    let mut swept = Swept::default();

    let reminders = db::transaction(async |_| {
        let mut due: Vec<Due> = db::query!(
            "UPDATE case_steps s SET reminded_at = {now} FROM cases c
             WHERE c.id = s.case_id AND c.status = 'open' AND s.completed_at IS NULL AND s.reminded_at IS NULL
               AND s.due_at > {now} AND s.due_at <= CAST({now} AS timestamptz) + make_interval(days => {reminder_days})
             RETURNING s.id AS step_id, NULL::bigint AS deadline_id, c.number, c.id::text AS case_id, c.case_type, c.case_type_version,
                       c.jurisdiction_path, c.assignee_id, s.step AS subject,
                       to_char(s.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at"
        )
        .update_returning_all_as()
        .await?;
        due.extend(
            db::query!(
                "UPDATE case_deadlines d SET reminded_at = {now} FROM cases c
                 WHERE c.id = d.case_id AND c.status = 'open' AND d.met_at IS NULL AND d.reminded_at IS NULL
                   AND d.due_at > {now} AND d.due_at <= CAST({now} AS timestamptz) + make_interval(days => {reminder_days})
                 RETURNING NULL::bigint AS step_id, d.id AS deadline_id, c.number, c.id::text AS case_id, c.case_type, c.case_type_version,
                           c.jurisdiction_path, c.assignee_id, d.period AS subject,
                           to_char(d.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at"
            )
            .update_returning_all_as::<Due>()
            .await?,
        );
        alert_all(&due, "reminder", &[Audience::Holder]).await?;

        Ok(due.len())
    })
    .await?;
    swept.reminders = reminders;

    swept.closings = db::transaction(async |_| {
        let due: Vec<Due> = db::query!(
            "UPDATE case_deadlines d SET closed_at = {now} FROM cases c
             WHERE c.id = d.case_id AND c.status = 'open' AND d.kind = 'window' AND d.closed_at IS NULL
               AND d.due_at <= {now}
             RETURNING NULL::bigint AS step_id, d.id AS deadline_id, c.number, c.id::text AS case_id, c.case_type, c.case_type_version,
                       c.jurisdiction_path, c.assignee_id, d.period AS subject,
                       to_char(d.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at"
        )
        .update_returning_all_as()
        .await?;
        alert_all(&due, "closed", &[Audience::Holder]).await?;

        Ok(due.len())
    })
    .await?;

    swept.breaches = db::transaction(async |_| {
        let mut due: Vec<Due> = db::query!(
            "UPDATE case_steps s SET breached_at = {now} FROM cases c
             WHERE c.id = s.case_id AND c.status = 'open' AND s.completed_at IS NULL AND s.breached_at IS NULL
               AND s.due_at <= {now}
             RETURNING s.id AS step_id, NULL::bigint AS deadline_id, c.number, c.id::text AS case_id, c.case_type, c.case_type_version,
                       c.jurisdiction_path, c.assignee_id, s.step AS subject,
                       to_char(s.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at"
        )
        .update_returning_all_as()
        .await?;
        due.extend(
            db::query!(
                "UPDATE case_deadlines d SET breached_at = {now} FROM cases c
                 WHERE c.id = d.case_id AND c.status = 'open' AND d.kind = 'duty' AND d.met_at IS NULL
                   AND d.breached_at IS NULL AND d.due_at <= {now}
                 RETURNING NULL::bigint AS step_id, d.id AS deadline_id, c.number, c.id::text AS case_id, c.case_type, c.case_type_version,
                           c.jurisdiction_path, c.assignee_id, d.period AS subject,
                           to_char(d.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at"
            )
            .update_returning_all_as::<Due>()
            .await?,
        );
        let alerted = alert_all(&due, "breach", &[Audience::Holder, Audience::Supervisors]).await?;
        audit_all(&due, &alerted, "deadline_breached").await?;

        Ok(due.len())
    })
    .await?;

    swept.escalations = db::transaction(async |_| {
        let mut due: Vec<Due> = db::query!(
            "UPDATE case_steps s SET escalated_at = {now} FROM cases c
             WHERE c.id = s.case_id AND c.status = 'open' AND s.completed_at IS NULL AND s.escalated_at IS NULL
               AND s.breached_at + make_interval(days => {escalation_days}) <= {now}
             RETURNING s.id AS step_id, NULL::bigint AS deadline_id, c.number, c.id::text AS case_id, c.case_type, c.case_type_version,
                       c.jurisdiction_path, c.assignee_id, s.step AS subject,
                       to_char(s.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at"
        )
        .update_returning_all_as()
        .await?;
        due.extend(
            db::query!(
                "UPDATE case_deadlines d SET escalated_at = {now} FROM cases c
                 WHERE c.id = d.case_id AND c.status = 'open' AND d.kind = 'duty' AND d.met_at IS NULL
                   AND d.escalated_at IS NULL AND d.breached_at + make_interval(days => {escalation_days}) <= {now}
                 RETURNING NULL::bigint AS step_id, d.id AS deadline_id, c.number, c.id::text AS case_id, c.case_type, c.case_type_version,
                           c.jurisdiction_path, c.assignee_id, d.period AS subject,
                           to_char(d.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at"
            )
            .update_returning_all_as::<Due>()
            .await?,
        );
        let alerted = alert_all(&due, "escalation", &[Audience::Above]).await?;
        audit_all(&due, &alerted, "deadline_escalated").await?;

        Ok(due.len())
    })
    .await?;

    Ok(swept)
}

/// The officer's own alerts, unread first, newest first.
pub async fn alerts_for(user: &User) -> laravel::Result<Vec<Alert>> {
    let user_id = user.id as i64;

    db::query!(
        "SELECT a.id, a.kind, a.subject, a.case_step_id IS NOT NULL AS on_step, c.number,
                to_char(a.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at,
                to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                to_char(a.read_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS read_at
         FROM deadline_alerts a JOIN cases c ON c.id = a.case_id
         WHERE a.user_id = {user_id}
         ORDER BY a.read_at IS NOT NULL, a.created_at DESC, a.id DESC LIMIT 200"
    )
    .select_as()
    .await
}

/// Marks one of the officer's own alerts read; another officer's alert is left alone.
pub async fn mark_read(user: &User, alert_id: i64) -> laravel::Result<bool> {
    let (user_id, now) = (user.id as i64, laravel::now().timestamp());

    let updated = db::query!(
        "UPDATE deadline_alerts SET read_at = COALESCE(read_at, {now})
         WHERE id = {alert_id} AND user_id = {user_id}"
    )
    .update()
    .await?;

    Ok(updated > 0)
}

async fn work_refusal(officer: &User, case: &Case) -> laravel::Result<Option<String>> {
    let refusal = if case.status != "open" {
        Some("this case is closed")
    } else if !cases::works_on(officer, case).await? {
        Some("you may not work on this case")
    } else {
        None
    };

    Ok(refusal.map(String::from))
}

/// Alerts every officer in the audiences for each deadline, returning who was alerted for each.
async fn alert_all(due: &[Due], kind: &str, audiences: &[Audience]) -> laravel::Result<Vec<Vec<i64>>> {
    let now = laravel::now().timestamp();
    let mut alerted = Vec::with_capacity(due.len());

    for item in due {
        let mut recipients: Vec<i64> = Vec::new();
        for audience in audiences {
            for user_id in audience_of(item, *audience).await? {
                if !recipients.contains(&user_id) {
                    recipients.push(user_id);
                }
            }
        }

        for user_id in &recipients {
            let (case_id, step_id, deadline_id, subject, due_at) = (
                &item.case_id,
                item.step_id,
                item.deadline_id,
                &item.subject,
                &item.due_at,
            );
            db::query!(
                "INSERT INTO deadline_alerts (user_id, case_id, case_step_id, case_deadline_id, kind, subject, due_at, created_at)
                 VALUES ({user_id}, CAST({case_id} AS uuid), {step_id}, {deadline_id}, {kind}, {subject},
                         CAST({due_at} AS timestamptz), {now})"
            )
            .insert()
            .await?;
        }
        alerted.push(recipients);
    }

    Ok(alerted)
}

async fn audit_all(due: &[Due], alerted: &[Vec<i64>], action: &str) -> laravel::Result<()> {
    for (item, recipients) in due.iter().zip(alerted) {
        let after = serde_json::json!({
            "subject": item.subject,
            "on_step": item.step_id.is_some(),
            "due_at": item.due_at,
            "alerted": recipients,
        });
        record(&Actor::system(), &item.number, action, after, None).await?;
    }

    Ok(())
}

/// The holder, or every officer who works an unassigned case (BR-DL-05); the supervisors over the
/// case's unit (BR-DL-07); or the supervisors a level up, falling back to those over the unit (BR-DL-08).
async fn audience_of(item: &Due, audience: Audience) -> laravel::Result<Vec<i64>> {
    let Some(case_type) = case_types::find(&item.case_type, item.case_type_version).await? else {
        return Ok(Vec::new());
    };
    let (officer_roles, approver_roles) = (roles(&case_type.officers), roles(&case_type.approvers));
    let unit = item.jurisdiction_path.as_str();

    let officers = match audience {
        Audience::Holder => match item.assignee_id {
            Some(holder) => vec![holder],
            None => officers_over(&officer_roles, unit, false).await?,
        },
        Audience::Supervisors => officers_over(&approver_roles, unit, false).await?,
        Audience::Above => match officers_over(&approver_roles, unit, true).await? {
            above if above.is_empty() => officers_over(&approver_roles, unit, false).await?,
            above => above,
        },
    };

    let mut eligible = Vec::new();
    for user_id in officers {
        if is_active(user_id).await? && !coi::is_conflicted(user_id as u64, &item.number).await? {
            eligible.push(user_id);
        }
    }

    Ok(eligible)
}

/// Officers holding one of the roles over the unit, or with `above` only over its parent unit.
async fn officers_over(roles: &[&str], unit: &str, above: bool) -> laravel::Result<Vec<i64>> {
    let target = if above {
        unit.rsplit_once('.').map(|(parent, _)| parent)
    } else {
        Some(unit)
    };

    let assignments = db::query!(
        "SELECT a.user_id, a.role_code, a.jurisdiction_path FROM role_assignments a
         JOIN users u ON u.id = a.user_id
         WHERE a.revoked_at IS NULL AND u.disabled_at IS NULL ORDER BY a.user_id"
    )
    .select()
    .await?;

    let mut officers = Vec::new();
    for row in assignments {
        let (user_id, role, jurisdiction): (i64, String, Option<String>) = (
            row.try_get("user_id")?,
            row.try_get("role_code")?,
            row.try_get("jurisdiction_path")?,
        );
        let covers = match target {
            Some(target) => jurisdiction_covers(jurisdiction.as_deref(), target),
            None => jurisdiction.is_none(),
        };
        if roles.contains(&role.as_str()) && covers && !officers.contains(&user_id) {
            officers.push(user_id);
        }
    }

    Ok(officers)
}

async fn is_active(user_id: i64) -> laravel::Result<bool> {
    Ok(
        db::query!("SELECT EXISTS (SELECT 1 FROM users WHERE id = {user_id} AND disabled_at IS NULL)")
            .scalar::<bool>()
            .await?
            .unwrap_or(false),
    )
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Window => "window",
        Kind::Duty => "duty",
    }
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
