//! Case type definitions as data (B5.2): the steps of each kind of case, who may close each, its
//! deadline, and the land-rules guards a step must pass before the case moves on.

use land_rules::{Facts, Guard, Outcome};
use laravel::db;
use serde::Serialize;

use crate::actions::rule_sets;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StepDefinition {
    pub position: i32,
    pub step: String,
    pub roles: Vec<String>,
    pub deadline_days: i32,
    pub guards: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseType {
    pub code: String,
    pub version: i32,
    pub name_en: String,
    pub name_ar: String,
    pub officers: Vec<String>,
    pub approvers: Vec<String>,
    pub steps: Vec<StepDefinition>,
}

impl CaseType {
    pub fn first_step(&self) -> &StepDefinition {
        &self.steps[0]
    }

    pub fn step(&self, name: &str) -> Option<&StepDefinition> {
        self.steps.iter().find(|step| step.step == name)
    }

    pub fn step_after(&self, name: &str) -> Option<&StepDefinition> {
        let position = self.steps.iter().position(|step| step.step == name)?;

        self.steps.get(position + 1)
    }

    pub fn is_last(&self, name: &str) -> bool {
        self.steps.last().is_some_and(|step| step.step == name)
    }

    /// Everyone who may work on or hold a case of this type: its officers and approvers.
    pub fn case_roles(&self) -> Vec<&str> {
        let mut roles = roles(&self.officers);
        roles.extend(self.approvers.iter().map(String::as_str));

        roles
    }
}

pub fn roles(codes: &[String]) -> Vec<&str> {
    codes.iter().map(String::as_str).collect()
}

#[derive(Debug, db::FromRow)]
struct TypeRow {
    code: String,
    version: i32,
    name_en: String,
    name_ar: String,
    officers: String,
    approvers: String,
}

#[derive(Debug, db::FromRow)]
struct StepRow {
    code: String,
    version: i32,
    position: i32,
    step: String,
    roles: String,
    deadline_days: i32,
    guards: String,
}

fn split(list: &str) -> Vec<String> {
    list.split(',')
        .filter(|item| !item.is_empty())
        .map(String::from)
        .collect()
}

/// The latest version of every case type, in the order the registry lists them.
pub async fn current() -> laravel::Result<Vec<CaseType>> {
    let types: Vec<TypeRow> = db::query!(
        "SELECT DISTINCT ON (code) code, version, name_en, name_ar,
                array_to_string(officers, ',') AS officers, array_to_string(approvers, ',') AS approvers
         FROM case_types ORDER BY code, version DESC"
    )
    .select_as()
    .await?;

    assemble(types).await
}

/// The latest version of one case type, which new cases open under.
pub async fn latest(code: &str) -> laravel::Result<Option<CaseType>> {
    Ok(current().await?.into_iter().find(|case_type| case_type.code == code))
}

/// The version of a case type an existing case opened under.
pub async fn find(code: &str, version: i32) -> laravel::Result<Option<CaseType>> {
    let types: Vec<TypeRow> = db::query!(
        "SELECT code, version, name_en, name_ar,
                array_to_string(officers, ',') AS officers, array_to_string(approvers, ',') AS approvers
         FROM case_types WHERE code = {code} AND version = {version}"
    )
    .select_as()
    .await?;

    Ok(assemble(types).await?.pop())
}

async fn assemble(types: Vec<TypeRow>) -> laravel::Result<Vec<CaseType>> {
    let steps: Vec<StepRow> = db::query!(
        "SELECT code, version, position, step, array_to_string(roles, ',') AS roles, deadline_days,
                array_to_string(guards, ',') AS guards
         FROM case_type_steps ORDER BY code, version, position"
    )
    .select_as()
    .await?;

    let mut types: Vec<CaseType> = types
        .into_iter()
        .map(|row| CaseType {
            steps: steps
                .iter()
                .filter(|step| step.code == row.code && step.version == row.version)
                .map(|step| StepDefinition {
                    position: step.position,
                    step: step.step.clone(),
                    roles: split(&step.roles),
                    deadline_days: step.deadline_days,
                    guards: split(&step.guards),
                })
                .collect(),
            officers: split(&row.officers),
            approvers: split(&row.approvers),
            code: row.code,
            version: row.version,
            name_en: row.name_en,
            name_ar: row.name_ar,
        })
        .filter(|case_type| !case_type.steps.is_empty())
        .collect();
    types.sort_by_key(|case_type| registry_order(&case_type.code));

    Ok(types)
}

fn registry_order(code: &str) -> usize {
    const ORDER: [&str; 5] = [
        "sporadic_registration",
        "transfer",
        "allocation",
        "spatial_conflict",
        "correction",
    ];

    ORDER.iter().position(|known| *known == code).unwrap_or(ORDER.len())
}

/// The case a step guard looks at.
pub struct Subject<'a> {
    pub case_id: &'a str,
    pub number: &'a str,
    pub parcel_id: Option<&'a str>,
}

/// The outcome of a step's guards, with the rule set version they read.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub outcomes: Vec<Outcome>,
    pub rule_set_version: i32,
}

impl Checked {
    pub fn refusal(&self) -> Option<String> {
        self.outcomes
            .iter()
            .find(|outcome| !outcome.passed)
            .and_then(|outcome| outcome.reason.clone())
    }
}

/// Runs the step's guards for the officer closing it and records their outcomes on the open step.
pub async fn check(step: &StepDefinition, subject: &Subject<'_>, officer_id: u64) -> laravel::Result<Checked> {
    let rules = rule_sets::current().await?;
    let facts = facts(subject, officer_id).await?;
    let thresholds = rules.thresholds();
    let outcomes: Vec<Outcome> = step
        .guards
        .iter()
        .filter_map(|name| Guard::named(name))
        .map(|guard| guard.check(&facts, &thresholds))
        .collect();
    let checked = Checked {
        outcomes,
        rule_set_version: rules.version as i32,
    };

    let (case_id, version) = (subject.case_id, checked.rule_set_version);
    let outcomes = serde_json::to_string(&checked.outcomes)?;
    db::query!(
        "UPDATE case_steps SET guard_outcomes = CAST({outcomes} AS jsonb), rule_set_version = {version}
         WHERE case_id = CAST({case_id} AS uuid) AND completed_at IS NULL"
    )
    .update()
    .await?;

    Ok(checked)
}

async fn facts(subject: &Subject<'_>, officer_id: u64) -> laravel::Result<Facts> {
    let (case_id, number, officer) = (subject.case_id, subject.number, officer_id as i64);

    let previous_officer = db::query!(
        "SELECT completed_by FROM case_steps
         WHERE case_id = CAST({case_id} AS uuid) AND completed_at IS NOT NULL
         ORDER BY completed_at DESC, id DESC LIMIT 1"
    )
    .scalar::<i64>()
    .await?;
    let conflicted = db::query!(
        "SELECT count(*) FROM coi_declarations
         WHERE case_ref = {number}
           AND (user_id = {officer}
                OR user_id IN (SELECT completed_by FROM case_steps WHERE case_id = CAST({case_id} AS uuid)))"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    let consulted = db::query!(
        "SELECT count(*) FROM consultations WHERE case_id = CAST({case_id} AS uuid) AND closed_at IS NOT NULL"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let mut facts = Facts {
        officer_id,
        previous_officer_id: previous_officer.map(|id| id as u64),
        conflicted_officers: conflicted as u32,
        closed_consultations: consulted as u32,
        ..Facts::default()
    };

    if let Some(parcel) = subject.parcel_id {
        facts.parcel_area_m2 = db::query!("SELECT area_m2 FROM parcels WHERE id = CAST({parcel} AS uuid)")
            .scalar::<f64>()
            .await?;
        let owners = db::query!(
            "SELECT count(*) FROM rights
             WHERE parcel_id = CAST({parcel} AS uuid) AND status = 'live' AND is_ownership_class"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        let held = db::query!(
            "SELECT count(*) FROM protected_layer_conflicts WHERE parcel_id = CAST({parcel} AS uuid) AND status = 'open'"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        facts.live_ownership_rights = Some(owners as u32);
        facts.open_protected_conflicts = Some(held as u32);
    }

    Ok(facts)
}
