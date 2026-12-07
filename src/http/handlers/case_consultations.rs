use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::cases::{self, Acted};
use crate::actions::consultations::{self, Attendance, Meeting, Notice};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewConsultation {
    #[validate(required, max_length(2000))]
    pub agenda: String,
    #[validate(required, max_length(300))]
    pub place: String,
    #[validate(required, date)]
    pub planned_on: String,
    #[validate(required, date)]
    pub notice_given_on: String,
    #[validate(required, max_items(6), distinct, each(required, max_length(30)))]
    pub notice_methods: Vec<String>,
    #[validate(required, max_length(4000))]
    pub notice_text: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MeetingRecord {
    #[validate(required, date)]
    pub held_on: String,
    #[validate(required, max_length(300))]
    pub chaired_by: String,
    #[validate(required, max_length(20000))]
    pub minutes: String,
    #[validate(required, max_items(20))]
    pub attendance: Vec<AttendanceRow>,
}

#[laravel::input]
pub struct AttendanceRow {
    #[validate(required, max_length(40))]
    pub role: String,
    #[validate(required, max_value(100000))]
    pub women: u32,
    #[validate(required, max_value(100000))]
    pub men: u32,
}

/// An officer who works the case gives notice of a consultation (B5.3).
pub async fn store(
    officer: Authenticated<User>,
    Params(number): Params<String>,
    input: ValidRequest<NewConsultation>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));
    let notice = Notice {
        agenda: &input.agenda,
        place: &input.place,
        planned_on: &input.planned_on,
        notice_given_on: &input.notice_given_on,
        notice_methods: &input.notice_methods,
        notice_text: &input.notice_text,
    };

    match consultations::schedule(&officer, &actor, &number, notice).await? {
        Acted::Done(id) => Ok(Redirect::to(format!("/cases/{number}/consultations/{id}"))),
        Acted::Refused(reason) => invalid!(agenda => reason),
    }
}

/// One consultation with its notice, attendance, signatories and objections.
pub async fn show(
    user: Authenticated<User>,
    Params((number, consultation_id)): Params<(String, i64)>,
) -> laravel::Result<Page> {
    let Some(case) = cases::find(&number).await? else {
        return Err(laravel::abort(404));
    };
    if !cases::can_read(&user, &case).await? {
        return Err(laravel::abort(403));
    }
    let Some(consultation) = consultations::find(&case, consultation_id).await? else {
        return Err(laravel::abort(404));
    };
    let works = case.status == "open" && consultation.status != "closed" && cases::works_on(&user, &case).await?;

    Ok(inertia::render(
        "Consultations/Show",
        props! {
            "attendance" => consultations::attendance(consultation_id).await?,
            "signatories" => consultations::signatories(consultation_id).await?,
            "objections" => consultations::objections(consultation_id).await?,
            "roles" => &consultations::ROLES,
            "canWork" => works,
            "consultation" => consultation,
            "case" => serde_json::json!({
                "number": case.number, "case_type": case.case_type, "summary": case.summary,
                "status": case.status, "current_step": case.current_step,
            }),
        },
    ))
}

/// Records the meeting: date, chair, minutes and attendance by role and gender (B5.3).
pub async fn update(
    officer: Authenticated<User>,
    Params((number, consultation_id)): Params<(String, i64)>,
    input: ValidRequest<MeetingRecord>,
) -> laravel::Result<Redirect> {
    let actor = Actor::user(&officer, Some(input.request().ip().to_string()));
    let attendance: Vec<Attendance> = input
        .attendance
        .iter()
        .map(|row| Attendance {
            role: row.role.clone(),
            women: row.women as i32,
            men: row.men as i32,
        })
        .collect();
    let meeting = Meeting {
        held_on: &input.held_on,
        chaired_by: &input.chaired_by,
        minutes: &input.minutes,
        attendance: &attendance,
    };

    match consultations::record_meeting(&officer, &actor, &number, consultation_id, meeting).await? {
        Acted::Done(_) => Ok(Redirect::back()),
        Acted::Refused(reason) => invalid!(held_on => reason),
    }
}
