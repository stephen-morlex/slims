//! Consultations (B5.3, s.41): a community meeting on a case, called by a notice, recorded with
//! attendance by role and gender, minutes, the marks of those who signed or thumbprinted them, and the
//! objections raised. A closed consultation is what the `consultation_held` step guard looks for.

use laravel::db;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::actions::cases::{self, Acted, Case};
use crate::actions::deadlines;
use crate::models::User;
use crate::support::actor::Actor;

pub const NOTICE_PERIOD: &str = "consultation_notice";

pub const NOTICE_METHODS: [&str; 6] = ["board", "radio", "announcement", "place_of_worship", "letter", "sms"];

pub const ROLES: [&str; 9] = [
    "community_member",
    "elder",
    "youth",
    "women_group",
    "traditional_authority",
    "payam_land_council",
    "county_land_authority",
    "applicant",
    "other",
];

pub const GENDERS: [&str; 2] = ["female", "male"];

pub const MARKS: [&str; 2] = ["signature", "thumbprint"];

pub const OUTCOMES: [&str; 4] = ["answered", "withdrawn", "upheld", "referred"];

pub struct Notice<'a> {
    pub agenda: &'a str,
    pub place: &'a str,
    pub planned_on: &'a str,
    pub notice_given_on: &'a str,
    pub notice_methods: &'a [String],
    pub notice_text: &'a str,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Attendance {
    pub role: String,
    pub women: i32,
    pub men: i32,
}

pub struct Meeting<'a> {
    pub held_on: &'a str,
    pub chaired_by: &'a str,
    pub minutes: &'a str,
    pub attendance: &'a [Attendance],
}

pub struct Signatory<'a> {
    pub name: &'a str,
    pub role: &'a str,
    pub gender: &'a str,
    pub mark: &'a str,
    pub witnessed_by: Option<&'a str>,
}

pub struct Objection<'a> {
    pub objector_name: &'a str,
    pub objector_gender: &'a str,
    pub grounds: &'a str,
    pub raised_on: &'a str,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Consultation {
    pub id: i64,
    pub step: String,
    pub agenda: String,
    pub place: String,
    pub planned_on: String,
    pub notice_given_on: String,
    pub notice_methods: String,
    pub notice_text: String,
    pub notice_due_on: String,
    pub scheduled_by_name: String,
    pub held_on: Option<String>,
    pub chaired_by: Option<String>,
    pub minutes: Option<String>,
    pub recorded_by_name: Option<String>,
    pub closed_by_name: Option<String>,
    pub closed_at: Option<String>,
    pub women: i64,
    pub men: i64,
    pub signatories: i64,
    pub objections: i64,
    pub unanswered: i64,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct SignatoryRecord {
    pub id: i64,
    pub name: String,
    pub role: String,
    pub gender: String,
    pub mark: String,
    pub witnessed_by: Option<String>,
    pub recorded_by_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct ObjectionRecord {
    pub id: i64,
    pub objector_name: String,
    pub objector_gender: String,
    pub grounds: String,
    pub raised_on: String,
    pub recorded_by_name: String,
    pub outcome: Option<String>,
    pub response: Option<String>,
    pub responded_by_name: Option<String>,
}

/// Gives notice of a consultation and starts its notice window from the day notice was given (BR-CON-01, 02).
pub async fn schedule(officer: &User, actor: &Actor, number: &str, notice: Notice<'_>) -> laravel::Result<Acted> {
    let case = match workable(officer, number).await? {
        Ok(case) => case,
        Err(refusal) => return Ok(Acted::Refused(refusal)),
    };
    let (Ok(given), Ok(planned)) = (
        notice.notice_given_on.parse::<Date>(),
        notice.planned_on.parse::<Date>(),
    ) else {
        return Ok(Acted::Refused("give the dates as YYYY-MM-DD".into()));
    };
    if notice.notice_methods.is_empty()
        || notice
            .notice_methods
            .iter()
            .any(|method| !NOTICE_METHODS.contains(&method.as_str()))
    {
        return Ok(Acted::Refused("choose how notice was given".into()));
    }
    let notice_days = notice_days().await?;
    let (planned, given) = (planned.to_string(), given.to_string());
    let gives_time = db::query!("SELECT CAST({planned} AS date) >= CAST({given} AS date) + {notice_days}")
        .scalar::<bool>()
        .await?;
    if gives_time != Some(true) {
        return Ok(Acted::Refused(format!(
            "the meeting must be at least {notice_days} days after notice is given"
        )));
    }

    db::transaction(async |_| {
        let case_id = &case.id;
        db::query!("SELECT id FROM cases WHERE id = CAST({case_id} AS uuid) FOR UPDATE")
            .select_one()
            .await?;
        let open = db::query!(
            "SELECT EXISTS (SELECT 1 FROM consultations WHERE case_id = CAST({case_id} AS uuid) AND closed_at IS NULL)"
        )
        .scalar::<bool>()
        .await?;
        if open == Some(true) {
            return Ok(Acted::Refused(
                "this case already has a consultation that is not closed".into(),
            ));
        }
        let deadline_id = match deadlines::start(officer, actor, number, NOTICE_PERIOD, notice.notice_given_on).await? {
            Acted::Done(id) => id.parse::<i64>().expect("deadline id"),
            Acted::Refused(reason) => return Ok(Acted::Refused(reason)),
        };
        let methods = notice.notice_methods.join(",");
        let (step, scheduled_by, now) = (&case.current_step, officer.id as i64, laravel::now().timestamp());
        let (agenda, place, text) = (notice.agenda, notice.place, notice.notice_text);
        let id = db::query!(
            "INSERT INTO consultations (case_id, step, agenda, place, planned_on, notice_given_on, notice_methods,
                                        notice_text, notice_deadline_id, scheduled_by, scheduled_at)
             VALUES (CAST({case_id} AS uuid), {step}, {agenda}, {place}, CAST({planned} AS date), CAST({given} AS date),
                     string_to_array({methods}, ','), {text}, {deadline_id}, {scheduled_by}, {now})
             RETURNING id"
        )
        .insert_returning_id()
        .await?
        .expect("consultation id");

        let after = serde_json::json!({
            "consultation": id, "step": step, "place": place, "planned_on": planned,
            "notice_given_on": given, "notice_methods": notice.notice_methods,
        });
        record(actor, number, "consultation_scheduled", after, Some(agenda)).await?;

        Ok(Acted::Done(id.to_string()))
    })
    .await
}

/// Records the meeting once its notice window has run: date, chair, minutes and attendance by role,
/// with women and men counted apart (BR-CON-03). Until the consultation closes it may be recorded again.
pub async fn record_meeting(
    officer: &User,
    actor: &Actor,
    number: &str,
    consultation_id: i64,
    meeting: Meeting<'_>,
) -> laravel::Result<Acted> {
    let case = match workable(officer, number).await? {
        Ok(case) => case,
        Err(refusal) => return Ok(Acted::Refused(refusal)),
    };
    let Ok(held) = meeting.held_on.parse::<Date>() else {
        return Ok(Acted::Refused("give the date the meeting was held".into()));
    };
    if held > laravel::time::today() {
        return Ok(Acted::Refused("a meeting cannot be recorded before it is held".into()));
    }
    if let Some(refusal) = attendance_refusal(meeting.attendance) {
        return Ok(Acted::Refused(refusal.into()));
    }

    db::transaction(async |_| {
        let Some(locked) = lock(&case, consultation_id).await? else {
            return Ok(Acted::Refused("there is no such consultation on this case".into()));
        };
        if locked.closed {
            return Ok(Acted::Refused("this consultation is closed".into()));
        }
        let held = held.to_string();
        if held < locked.notice_due_on {
            return Ok(Acted::Refused(format!(
                "the notice period runs until {}; the meeting cannot be held before then",
                locked.notice_due_on
            )));
        }

        let (recorded_by, now) = (officer.id as i64, laravel::now().timestamp());
        let (chaired_by, minutes) = (meeting.chaired_by, meeting.minutes);
        db::query!(
            "UPDATE consultations SET held_on = CAST({held} AS date), chaired_by = {chaired_by}, minutes = {minutes},
                                      recorded_by = {recorded_by}, recorded_at = {now}
             WHERE id = {consultation_id}"
        )
        .update()
        .await?;
        db::query!("DELETE FROM consultation_attendance WHERE consultation_id = {consultation_id}")
            .delete()
            .await?;
        for row in meeting.attendance {
            let (role, women, men) = (&row.role, row.women, row.men);
            db::query!(
                "INSERT INTO consultation_attendance (consultation_id, role, women, men)
                 VALUES ({consultation_id}, {role}, {women}, {men})"
            )
            .insert()
            .await?;
        }

        let (women, men): (i32, i32) = meeting
            .attendance
            .iter()
            .fold((0, 0), |(women, men), row| (women + row.women, men + row.men));
        let after = serde_json::json!({
            "consultation": consultation_id, "held_on": held, "chaired_by": chaired_by,
            "women": women, "men": men, "attendance": meeting.attendance,
        });
        record(actor, number, "consultation_recorded", after, None).await?;

        Ok(Acted::Done(consultation_id.to_string()))
    })
    .await
}

/// Records one person who signed or thumbprinted the minutes; a thumbprint needs a witness (BR-CON-04).
pub async fn add_signatory(
    officer: &User,
    actor: &Actor,
    number: &str,
    consultation_id: i64,
    signatory: Signatory<'_>,
) -> laravel::Result<Acted> {
    let case = match workable(officer, number).await? {
        Ok(case) => case,
        Err(refusal) => return Ok(Acted::Refused(refusal)),
    };
    let witness = signatory
        .witnessed_by
        .map(str::trim)
        .filter(|witness| !witness.is_empty());
    let refusal = if !ROLES.contains(&signatory.role) {
        Some("choose the signatory's role")
    } else if !GENDERS.contains(&signatory.gender) {
        Some("choose the signatory's gender")
    } else if !MARKS.contains(&signatory.mark) {
        Some("choose a signature or a thumbprint")
    } else if signatory.mark == "thumbprint" && witness.is_none() {
        Some("a thumbprint needs the name of the person who witnessed it")
    } else {
        None
    };
    if let Some(refusal) = refusal {
        return Ok(Acted::Refused(refusal.into()));
    }

    db::transaction(async |_| {
        let Some(locked) = lock(&case, consultation_id).await? else {
            return Ok(Acted::Refused("there is no such consultation on this case".into()));
        };
        if locked.closed {
            return Ok(Acted::Refused("this consultation is closed".into()));
        }
        if !locked.held {
            return Ok(Acted::Refused(
                "record the meeting before its minutes are signed".into(),
            ));
        }

        let (recorded_by, now) = (officer.id as i64, laravel::now().timestamp());
        let (name, role, gender, mark) = (signatory.name, signatory.role, signatory.gender, signatory.mark);
        let id = db::query!(
            "INSERT INTO consultation_signatories (consultation_id, name, role, gender, mark, witnessed_by,
                                                   recorded_by, recorded_at)
             VALUES ({consultation_id}, {name}, {role}, {gender}, {mark}, {witness}, {recorded_by}, {now})
             RETURNING id"
        )
        .insert_returning_id()
        .await?
        .expect("signatory id");

        let after = serde_json::json!({
            "consultation": consultation_id, "signatory": id, "name": name, "role": role,
            "gender": gender, "mark": mark, "witnessed_by": witness,
        });
        record(actor, number, "consultation_signed", after, None).await?;

        Ok(Acted::Done(id.to_string()))
    })
    .await
}

/// Logs an objection raised at or before the meeting (BR-CON-05).
pub async fn raise_objection(
    officer: &User,
    actor: &Actor,
    number: &str,
    consultation_id: i64,
    objection: Objection<'_>,
) -> laravel::Result<Acted> {
    let case = match workable(officer, number).await? {
        Ok(case) => case,
        Err(refusal) => return Ok(Acted::Refused(refusal)),
    };
    let Ok(raised) = objection.raised_on.parse::<Date>() else {
        return Ok(Acted::Refused("give the date the objection was raised".into()));
    };
    if raised > laravel::time::today() {
        return Ok(Acted::Refused("an objection cannot be raised in the future".into()));
    }
    if !GENDERS.contains(&objection.objector_gender) {
        return Ok(Acted::Refused("choose the objector's gender".into()));
    }

    db::transaction(async |_| {
        let Some(locked) = lock(&case, consultation_id).await? else {
            return Ok(Acted::Refused("there is no such consultation on this case".into()));
        };
        if locked.closed {
            return Ok(Acted::Refused("this consultation is closed".into()));
        }

        let (case_id, recorded_by, now, raised) = (
            &case.id,
            officer.id as i64,
            laravel::now().timestamp(),
            raised.to_string(),
        );
        let (name, gender, grounds) = (objection.objector_name, objection.objector_gender, objection.grounds);
        let id = db::query!(
            "INSERT INTO objections (case_id, consultation_id, objector_name, objector_gender, grounds, raised_on,
                                     recorded_by, recorded_at)
             VALUES (CAST({case_id} AS uuid), {consultation_id}, {name}, {gender}, {grounds}, CAST({raised} AS date),
                     {recorded_by}, {now})
             RETURNING id"
        )
        .insert_returning_id()
        .await?
        .expect("objection id");

        let after = serde_json::json!({
            "consultation": consultation_id, "objection": id, "objector": name, "gender": gender, "raised_on": raised,
        });
        record(actor, number, "objection_raised", after, Some(grounds)).await?;

        Ok(Acted::Done(id.to_string()))
    })
    .await
}

/// Records how an objection was dealt with: answered, withdrawn, upheld or referred (BR-CON-05).
pub async fn answer_objection(
    officer: &User,
    actor: &Actor,
    number: &str,
    consultation_id: i64,
    objection_id: i64,
    outcome: &str,
    response: &str,
) -> laravel::Result<Acted> {
    let case = match workable(officer, number).await? {
        Ok(case) => case,
        Err(refusal) => return Ok(Acted::Refused(refusal)),
    };
    if !OUTCOMES.contains(&outcome) {
        return Ok(Acted::Refused("choose how the objection was dealt with".into()));
    }

    db::transaction(async |_| {
        let Some(locked) = lock(&case, consultation_id).await? else {
            return Ok(Acted::Refused("there is no such consultation on this case".into()));
        };
        if locked.closed {
            return Ok(Acted::Refused("this consultation is closed".into()));
        }
        let answered = db::query!(
            "SELECT outcome IS NOT NULL FROM objections
             WHERE id = {objection_id} AND consultation_id = {consultation_id} FOR UPDATE"
        )
        .scalar::<bool>()
        .await?;
        match answered {
            None => return Ok(Acted::Refused("there is no such objection on this consultation".into())),
            Some(true) => return Ok(Acted::Refused("this objection has already been answered".into())),
            Some(false) => {}
        }

        let (responded_by, now) = (officer.id as i64, laravel::now().timestamp());
        db::query!(
            "UPDATE objections SET outcome = {outcome}, response = {response}, responded_by = {responded_by},
                                   responded_at = {now}
             WHERE id = {objection_id}"
        )
        .update()
        .await?;

        let after =
            serde_json::json!({ "consultation": consultation_id, "objection": objection_id, "outcome": outcome });
        record(actor, number, "objection_answered", after, Some(response)).await?;

        Ok(Acted::Done(outcome.to_string()))
    })
    .await
}

/// Closes the record once the meeting is recorded, someone has signed or thumbprinted the minutes and
/// every objection is answered; a closed consultation is read-only (BR-CON-06).
pub async fn close(officer: &User, actor: &Actor, number: &str, consultation_id: i64) -> laravel::Result<Acted> {
    let case = match workable(officer, number).await? {
        Ok(case) => case,
        Err(refusal) => return Ok(Acted::Refused(refusal)),
    };

    db::transaction(async |_| {
        let Some(locked) = lock(&case, consultation_id).await? else {
            return Ok(Acted::Refused("there is no such consultation on this case".into()));
        };
        let Some(consultation) = find(&case, consultation_id).await? else {
            return Ok(Acted::Refused("there is no such consultation on this case".into()));
        };
        let refusal = if locked.closed {
            Some("this consultation is already closed")
        } else if !locked.held {
            Some("record the meeting before closing the consultation")
        } else if consultation.signatories == 0 {
            Some("no one has signed or thumbprinted the minutes")
        } else if consultation.unanswered > 0 {
            Some("every objection must be answered before the consultation closes")
        } else {
            None
        };
        if let Some(refusal) = refusal {
            return Ok(Acted::Refused(refusal.into()));
        }

        let (closed_by, now) = (officer.id as i64, laravel::now().timestamp());
        db::query!("UPDATE consultations SET closed_by = {closed_by}, closed_at = {now} WHERE id = {consultation_id}")
            .update()
            .await?;

        let after = serde_json::json!({
            "consultation": consultation_id, "held_on": consultation.held_on, "women": consultation.women,
            "men": consultation.men, "signatories": consultation.signatories, "objections": consultation.objections,
        });
        record(actor, number, "consultation_closed", after, None).await?;

        Ok(Acted::Done(consultation_id.to_string()))
    })
    .await
}

/// Every consultation on a case, newest first, with its attendance totals and where it stands.
pub async fn for_case(case: &Case) -> laravel::Result<Vec<Consultation>> {
    let case_id = &case.id;

    db::query!(
        "SELECT c.id, c.step, c.agenda, c.place, c.notice_text, c.held_on::text AS held_on, c.chaired_by, c.minutes,
                c.planned_on::text AS planned_on, c.notice_given_on::text AS notice_given_on,
                array_to_string(c.notice_methods, ',') AS notice_methods,
                ((d.due_at AT TIME ZONE 'UTC')::date)::text AS notice_due_on,
                scheduler.name AS scheduled_by_name, recorder.name AS recorded_by_name, closer.name AS closed_by_name,
                to_char(c.closed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS closed_at,
                COALESCE((SELECT sum(a.women) FROM consultation_attendance a WHERE a.consultation_id = c.id), 0)::bigint AS women,
                COALESCE((SELECT sum(a.men) FROM consultation_attendance a WHERE a.consultation_id = c.id), 0)::bigint AS men,
                (SELECT count(*) FROM consultation_signatories s WHERE s.consultation_id = c.id) AS signatories,
                (SELECT count(*) FROM objections o WHERE o.consultation_id = c.id) AS objections,
                (SELECT count(*) FROM objections o WHERE o.consultation_id = c.id AND o.outcome IS NULL) AS unanswered,
                CASE
                    WHEN c.closed_at IS NOT NULL THEN 'closed'
                    WHEN c.held_on IS NOT NULL THEN 'held'
                    ELSE 'notice_given'
                END AS status
         FROM consultations c
         JOIN case_deadlines d ON d.id = c.notice_deadline_id
         JOIN users scheduler ON scheduler.id = c.scheduled_by
         LEFT JOIN users recorder ON recorder.id = c.recorded_by
         LEFT JOIN users closer ON closer.id = c.closed_by
         WHERE c.case_id = CAST({case_id} AS uuid)
         ORDER BY c.id DESC"
    )
    .select_as()
    .await
}

pub async fn find(case: &Case, consultation_id: i64) -> laravel::Result<Option<Consultation>> {
    Ok(for_case(case)
        .await?
        .into_iter()
        .find(|consultation| consultation.id == consultation_id))
}

pub async fn attendance(consultation_id: i64) -> laravel::Result<Vec<Attendance>> {
    let rows: Vec<Attendance> =
        db::query!("SELECT role, women, men FROM consultation_attendance WHERE consultation_id = {consultation_id}")
            .select_as()
            .await?;
    let position = |role: &str| ROLES.iter().position(|known| *known == role);
    let mut rows = rows;
    rows.sort_by_key(|row| position(&row.role));

    Ok(rows)
}

pub async fn signatories(consultation_id: i64) -> laravel::Result<Vec<SignatoryRecord>> {
    db::query!(
        "SELECT s.id, s.name, s.role, s.gender, s.mark, s.witnessed_by, recorder.name AS recorded_by_name
         FROM consultation_signatories s JOIN users recorder ON recorder.id = s.recorded_by
         WHERE s.consultation_id = {consultation_id} ORDER BY s.id"
    )
    .select_as()
    .await
}

pub async fn objections(consultation_id: i64) -> laravel::Result<Vec<ObjectionRecord>> {
    db::query!(
        "SELECT o.id, o.objector_name, o.objector_gender, o.grounds, o.raised_on::text AS raised_on,
                recorder.name AS recorded_by_name, o.outcome, o.response, responder.name AS responded_by_name
         FROM objections o
         JOIN users recorder ON recorder.id = o.recorded_by
         LEFT JOIN users responder ON responder.id = o.responded_by
         WHERE o.consultation_id = {consultation_id} ORDER BY o.outcome IS NOT NULL, o.id"
    )
    .select_as()
    .await
}

fn attendance_refusal(attendance: &[Attendance]) -> Option<&'static str> {
    let mut seen = Vec::new();
    for row in attendance {
        if !ROLES.contains(&row.role.as_str()) {
            return Some("choose a role for each attendance row");
        }
        if seen.contains(&row.role.as_str()) {
            return Some("count each role once");
        }
        if row.women < 0 || row.men < 0 {
            return Some("attendance counts cannot be negative");
        }
        seen.push(row.role.as_str());
    }

    (attendance.iter().map(|row| row.women + row.men).sum::<i32>() == 0)
        .then_some("record who attended, by role, with women and men counted apart")
}

async fn notice_days() -> laravel::Result<i32> {
    let period = deadlines::period(NOTICE_PERIOD).expect("the consultation notice period");

    Ok(crate::actions::rule_sets::current()
        .await?
        .period(period.parameter)
        .unwrap_or(period.default))
}

/// An open case the officer works on (BR-CASE-01, BR-GEN-04).
async fn workable(officer: &User, number: &str) -> laravel::Result<Result<Case, String>> {
    let Some(case) = cases::find(number).await? else {
        return Ok(Err("there is no such case".into()));
    };
    if case.status != "open" {
        return Ok(Err("this case is closed".into()));
    }
    if !cases::works_on(officer, &case).await? {
        return Ok(Err("you may not work on this case".into()));
    }

    Ok(Ok(case))
}

struct Locked {
    closed: bool,
    held: bool,
    notice_due_on: String,
}

async fn lock(case: &Case, consultation_id: i64) -> laravel::Result<Option<Locked>> {
    let case_id = &case.id;
    let Some(row) = db::query!(
        "SELECT c.closed_at IS NOT NULL AS closed, c.held_on IS NOT NULL AS held,
                ((d.due_at AT TIME ZONE 'UTC')::date)::text AS notice_due_on
         FROM consultations c JOIN case_deadlines d ON d.id = c.notice_deadline_id
         WHERE c.id = {consultation_id} AND c.case_id = CAST({case_id} AS uuid)
         FOR UPDATE OF c"
    )
    .select_one()
    .await?
    else {
        return Ok(None);
    };

    Ok(Some(Locked {
        closed: row.try_get("closed")?,
        held: row.try_get("held")?,
        notice_due_on: row.try_get("notice_due_on")?,
    }))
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
