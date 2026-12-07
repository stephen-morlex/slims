//! Officer work queues (B5.8, US-CLA-02): the open cases an officer should act on next, per role and
//! jurisdiction, overdue first and then by the nearest step or statutory deadline (BR-WQ-01 to BR-WQ-08).

use std::collections::HashMap;

use ladm_domain::jurisdiction_covers;
use laravel::db;
use serde::Serialize;

use crate::actions::case_types::{self, CaseType};
use crate::actions::{access, rule_sets};
use crate::models::User;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Mine,
    Confirm,
    Unassigned,
}

/// One of the officer's role assignments, which is one queue.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Queue {
    pub key: String,
    pub role_code: String,
    pub role_name: String,
    pub jurisdiction_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub number: String,
    pub case_type: String,
    pub jurisdiction_path: String,
    pub summary: String,
    pub current_step: String,
    pub section: Section,
    /// `step`, or the code of the statutory period that falls due first.
    pub next_subject: String,
    pub next_due_at: String,
    pub overdue: bool,
    pub due_soon: bool,
    /// The queues, by key, the case is in.
    pub queues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WorkQueue {
    pub queues: Vec<Queue>,
    pub items: Vec<Item>,
}

#[derive(Debug, db::FromRow)]
struct Row {
    number: String,
    case_type: String,
    case_type_version: i32,
    jurisdiction_path: String,
    summary: String,
    current_step: String,
    assignee_id: Option<i64>,
    pending: bool,
    proposed_by: Option<i64>,
    next_subject: String,
    next_due_at: String,
    overdue: bool,
    due_soon: bool,
}

pub async fn for_officer(user: &User) -> laravel::Result<WorkQueue> {
    let queues: Vec<Queue> = access::assignments(user.id)
        .await?
        .into_iter()
        .filter(|assignment| assignment.role_code != "ADM")
        .map(|assignment| Queue {
            key: format!(
                "{}@{}",
                assignment.role_code,
                assignment.jurisdiction_path.as_deref().unwrap_or("")
            ),
            role_code: assignment.role_code,
            role_name: assignment.role_name,
            jurisdiction_path: assignment.jurisdiction_path,
        })
        .collect();
    if queues.is_empty() {
        return Ok(WorkQueue {
            queues,
            items: Vec::new(),
        });
    }

    let mut types: HashMap<(String, i32), CaseType> = HashMap::new();
    let mut items = Vec::new();
    for row in open_cases(user).await? {
        let key = (row.case_type.clone(), row.case_type_version);
        if !types.contains_key(&key) {
            let case_type = case_types::find(&key.0, key.1)
                .await?
                .expect("a case's type version exists");
            types.insert(key.clone(), case_type);
        }
        if let Some(item) = place(user, &queues, &types[&key], row) {
            items.push(item);
        }
    }

    Ok(WorkQueue { queues, items })
}

/// Which section the case falls in for this officer, and through which of their queues.
fn place(user: &User, queues: &[Queue], case_type: &CaseType, row: Row) -> Option<Item> {
    let me = user.id as i64;
    let (section, roles): (Section, Vec<&str>) = if row.assignee_id == Some(me) {
        (Section::Mine, case_type.case_roles())
    } else if row.pending && row.proposed_by != Some(me) {
        (Section::Confirm, case_types::roles(&case_type.approvers))
    } else if row.assignee_id.is_none() && !row.pending {
        let step = case_type.step(&row.current_step)?;
        (Section::Unassigned, case_types::roles(&step.roles))
    } else {
        return None;
    };

    let through: Vec<String> = queues
        .iter()
        .filter(|queue| {
            roles.contains(&queue.role_code.as_str())
                && jurisdiction_covers(queue.jurisdiction_path.as_deref(), &row.jurisdiction_path)
        })
        .map(|queue| queue.key.clone())
        .collect();
    if through.is_empty() {
        return None;
    }

    Some(Item {
        number: row.number,
        case_type: row.case_type,
        jurisdiction_path: row.jurisdiction_path,
        summary: row.summary,
        current_step: row.current_step,
        section,
        next_subject: row.next_subject,
        next_due_at: row.next_due_at,
        overdue: row.overdue,
        due_soon: row.due_soon,
        queues: through,
    })
}

/// Open cases within the officer's jurisdictions that they have not declared a conflict on, each
/// with its nearest deadline: the step's, or an unmet duty's or a still-running window's.
async fn open_cases(user: &User) -> laravel::Result<Vec<Row>> {
    let (user_id, now) = (user.id as i64, laravel::now().timestamp());
    let reminder_days = rule_sets::current().await?.deadline_reminder_days();

    db::query!(
        "SELECT c.number, c.case_type, c.case_type_version, c.jurisdiction_path, c.summary, c.current_step,
                c.assignee_id, c.decision_id IS NOT NULL AS pending, d.proposed_by,
                CASE WHEN nd.due_at < c.due_at THEN nd.period ELSE 'step' END AS next_subject,
                to_char(LEAST(c.due_at, nd.due_at) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS next_due_at,
                (c.due_at < {now} OR COALESCE(nd.kind = 'duty' AND nd.due_at <= {now}, false)) AS overdue,
                LEAST(c.due_at, nd.due_at) <= CAST({now} AS timestamptz) + make_interval(days => {reminder_days})
                    AS due_soon
         FROM cases c
         LEFT JOIN decisions d ON d.id = c.decision_id
         LEFT JOIN LATERAL (
             SELECT period, kind, due_at FROM case_deadlines
             WHERE case_id = c.id AND met_at IS NULL AND (kind = 'duty' OR due_at > {now})
             ORDER BY due_at LIMIT 1
         ) nd ON true
         WHERE c.status = 'open'
           AND NOT EXISTS (SELECT 1 FROM coi_declarations x WHERE x.user_id = {user_id} AND x.case_ref = c.number)
           AND EXISTS (
               SELECT 1 FROM role_assignments a
               WHERE a.user_id = {user_id} AND a.revoked_at IS NULL AND a.role_code <> 'ADM'
                 AND (a.jurisdiction_path IS NULL OR c.jurisdiction_path = a.jurisdiction_path
                      OR left(c.jurisdiction_path, length(a.jurisdiction_path) + 1) = a.jurisdiction_path || '.'))
         ORDER BY overdue DESC, LEAST(c.due_at, nd.due_at), c.number
         LIMIT 1000"
    )
    .select_as()
    .await
}
