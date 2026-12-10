use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::case_types::{self, roles};
use crate::actions::cases::{self, Acted, NewCase};
use crate::actions::{access, coi, consultations, deadlines};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewCaseInput {
    #[validate(required, max_length(60))]
    pub case_type: String,
    #[validate(required, max_length(200))]
    pub jurisdiction_path: String,
    #[validate(max_length(36))]
    pub parcel_id: Option<String>,
    #[validate(max_length(200))]
    pub applicant_ref: Option<String>,
    #[validate(required, max_length(2000))]
    pub summary: String,
}

/// The cases within the officer's jurisdictions, open ones first by deadline (B5.1).
pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    let units = db::query!("SELECT path, name FROM admin_units ORDER BY path")
        .select()
        .await?
        .iter()
        .map(|row| {
            Ok(serde_json::json!({ "path": row.try_get::<String>("path")?, "name": row.try_get::<String>("name")? }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    let case_types = case_types::current().await?;
    let mut opens = false;
    for case_type in &case_types {
        opens |= access::holds(user.id, &roles(&case_type.officers), None).await?;
    }

    Ok(inertia::render(
        "Cases/Index",
        props! {
            "cases" => cases::visible_to(&user).await?,
            "caseTypes" => case_types,
            "units" => units,
            "canOpen" => opens,
        },
    ))
}

pub async fn store(user: Authenticated<User>, input: ValidRequest<NewCaseInput>) -> laravel::Result<Redirect> {
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));
    let blank_to_none = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(String::from)
    };
    let (parcel_id, applicant_ref) = (blank_to_none(&input.parcel_id), blank_to_none(&input.applicant_ref));

    let case = NewCase {
        case_type: &input.case_type,
        jurisdiction_path: &input.jurisdiction_path,
        parcel_id: parcel_id.as_deref(),
        applicant_ref: applicant_ref.as_deref(),
        summary: &input.summary,
    };

    match cases::open(&user, &actor, case).await? {
        Acted::Done(number) => Ok(Redirect::to(format!("/cases/{number}"))),
        Acted::Refused(reason) => invalid!(case_type => reason),
    }
}

/// One case with its steps, its pending or settled decision, and what this officer may do on it.
pub async fn show(user: Authenticated<User>, Params(number): Params<String>) -> laravel::Result<Page> {
    let Some(case) = cases::find(&number).await? else {
        return Err(laravel::abort(404));
    };
    if !cases::can_read(&user, &case).await? {
        return Err(laravel::abort(403));
    }
    let case_type = cases::case_type(&case).await?;
    let conflicted = coi::is_conflicted(user.id, &case.number).await?;
    let decides = case.status == "open"
        && case.decision_id.is_some()
        && case.proposed_by != Some(user.id as i64)
        && !conflicted
        && access::holds(user.id, &roles(&case_type.approvers), Some(&case.jurisdiction_path)).await?;

    Ok(inertia::render(
        "Cases/Show",
        props! {
            "steps" => cases::steps(&case).await?,
            "deadlines" => deadlines::for_case(&case).await?,
            "periods" => &deadlines::PERIODS,
            "consultations" => consultations::for_case(&case).await?,
            "candidates" => cases::candidates(&case).await?,
            "caseType" => case_type,
            "can" => serde_json::json!({
                "work": case.status == "open" && cases::works_on(&user, &case).await?,
                "decide": decides,
                "declare": case.status == "open" && !conflicted,
            }),
            "conflicted" => conflicted,
            "userId" => user.id,
            "case" => case,
        },
    ))
}
