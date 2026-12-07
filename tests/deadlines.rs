mod support;

use app::actions::cases::{self, Acted, NewCase};
use app::actions::{coi, deadlines};
use app::models::User;
use app::support::actor::Actor;
use laravel::testing::prelude::*;
use support::{admin_unit, officer};

const JUBA: &str = "ces.juba";

async fn units() -> laravel::Result<()> {
    admin_unit("ces", "state").await?;
    admin_unit(JUBA, "county").await
}

/// A sporadic registration case in Juba held by the clerk; its first step is due in 30 days.
async fn held_case(clerk: &User) -> laravel::Result<String> {
    let case = NewCase {
        case_type: "sporadic_registration",
        jurisdiction_path: JUBA,
        parcel_id: None,
        applicant_ref: Some("Applicant 17"),
        summary: "Holder applies to register a homestead plot",
    };
    let Acted::Done(number) = cases::open(clerk, &Actor::system(), case).await? else {
        panic!("case refused");
    };
    cases::assign(clerk, &Actor::system(), &number, clerk.id).await?;

    Ok(number)
}

async fn start(clerk: &User, number: &str, period: &str, began_on: &str) -> laravel::Result<i64> {
    match deadlines::start(clerk, &Actor::system(), number, period, began_on).await? {
        Acted::Done(id) => Ok(id.parse().expect("deadline id")),
        Acted::Refused(reason) => panic!("deadline refused: {reason}"),
    }
}

async fn alerts(user: &User, kind: &str) -> laravel::Result<i64> {
    let user_id = user.id as i64;

    Ok(
        laravel::db::query!("SELECT count(*) FROM deadline_alerts WHERE user_id = {user_id} AND kind = {kind}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0),
    )
}

async fn due_on(deadline_id: i64) -> laravel::Result<String> {
    Ok(laravel::db::query!(
        "SELECT to_char(due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') FROM case_deadlines WHERE id = {deadline_id}"
    )
    .scalar::<String>()
    .await?
    .expect("deadline"))
}

#[laravel::test]
async fn an_officer_starts_a_statutory_period_from_the_rule_set(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = held_case(&clerk).await?;

    app.post(format!("/cases/{number}/deadlines"))
        .acting_as(&clerk)
        .form([("period", "occupant_notice"), ("began_on", "2026-03-01")])
        .await
        .assert_redirect();

    app.assert_database_has(
        "case_deadlines",
        json!({ "period": "occupant_notice", "kind": "window", "rule_set_version": 1 }),
    )
    .await;
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "case", "action": "deadline_started" }),
    )
    .await;
    app.get(format!("/cases/{number}"))
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("deadlines", 1)
        .equals("deadlines.0.due_at", "2026-03-08T00:00:00Z")
        .equals("deadlines.0.state", "closed")
        .has_count("periods", 8);

    Ok(())
}

#[laravel::test]
async fn a_month_counts_to_the_last_day_of_a_shorter_month(_app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = held_case(&clerk).await?;

    let written = start(&clerk, &number, "written_notice", "2026-01-31").await?;
    let appeal = start(&clerk, &number, "appeal", "2024-02-29").await?;

    assert_eq!(due_on(written).await?, "2026-02-28");
    assert_eq!(due_on(appeal).await?, "2025-02-28");

    Ok(())
}

#[laravel::test]
async fn a_period_cannot_start_in_the_future_twice_or_by_an_outsider(app: Application) -> laravel::Result<()> {
    units().await?;
    admin_unit("ces.terekeka", "county").await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let outsider = officer("CLA", Some("ces.terekeka")).await?;
    let number = held_case(&clerk).await?;
    let tomorrow = laravel::time::today().tomorrow().expect("tomorrow").to_string();
    let today = laravel::time::today().to_string();

    for (user, period, began_on) in [
        (&clerk, "public_display", tomorrow.as_str()),
        (&clerk, "no_such_period", today.as_str()),
        (&outsider, "public_display", today.as_str()),
    ] {
        app.post(format!("/cases/{number}/deadlines"))
            .acting_as(user)
            .form([("period", period), ("began_on", began_on)])
            .await
            .assert_invalid(&["period"]);
    }
    start(&clerk, &number, "public_display", &today).await?;
    let again = deadlines::start(&clerk, &Actor::system(), &number, "public_display", &today).await?;

    assert!(matches!(again, Acted::Refused(reason) if reason.contains("already running")));
    app.assert_database_count("case_deadlines", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_duty_is_marked_met_but_a_window_only_runs_out(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = held_case(&clerk).await?;
    let today = laravel::time::today().to_string();
    let window = start(&clerk, &number, "public_display", &today).await?;
    let duty = start(&clerk, &number, "compensation_payment", &today).await?;

    app.patch(format!("/cases/{number}/deadlines/{window}"))
        .acting_as(&clerk)
        .form([("note", "Ended early")])
        .await
        .assert_invalid(&["note"]);
    app.patch(format!("/cases/{number}/deadlines/{duty}"))
        .acting_as(&clerk)
        .form([("note", "Paid by mobile money, receipt 4471")])
        .await
        .assert_redirect();

    app.assert_database_has(
        "case_deadlines",
        json!({ "period": "compensation_payment", "met_note": "Paid by mobile money, receipt 4471" }),
    )
    .await;
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "case", "action": "deadline_met" }),
    )
    .await;
    assert!(!deadlines::is_running(&cases::find(&number).await?.expect("case").id, "compensation_payment").await?);

    Ok(())
}

#[laravel::test]
async fn the_holder_is_reminded_once_before_a_step_falls_due(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let registrar = officer("REG", Some("ces")).await?;
    held_case(&clerk).await?;

    app.travel(26.days());
    assert_eq!(deadlines::sweep().await?.reminders, 0);
    app.travel(2.days());
    assert_eq!(deadlines::sweep().await?.reminders, 1);
    assert_eq!(deadlines::sweep().await?.reminders, 0);

    assert_eq!(alerts(&clerk, "reminder").await?, 1);
    assert_eq!(alerts(&registrar, "reminder").await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_missed_step_alerts_the_holder_and_supervisors_then_escalates(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let county_registrar = officer("REG", Some(JUBA)).await?;
    let state_registrar = officer("REG", Some("ces")).await?;
    let conflicted_registrar = officer("REG", Some("ces")).await?;
    let number = held_case(&clerk).await?;
    coi::declare(
        &conflicted_registrar,
        &Actor::system(),
        &number,
        None,
        "The applicant is my cousin",
    )
    .await?;

    app.travel(31.days());
    let swept = deadlines::sweep().await?;

    assert_eq!((swept.breaches, swept.escalations), (1, 0));
    assert_eq!(alerts(&clerk, "breach").await?, 1);
    assert_eq!(alerts(&county_registrar, "breach").await?, 1);
    assert_eq!(alerts(&state_registrar, "breach").await?, 1);
    assert_eq!(alerts(&conflicted_registrar, "breach").await?, 0);
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "case", "action": "deadline_breached" }),
    )
    .await;

    app.travel(7.days());
    let swept = deadlines::sweep().await?;

    assert_eq!((swept.breaches, swept.escalations), (0, 1));
    assert_eq!(alerts(&state_registrar, "escalation").await?, 1);
    assert_eq!(alerts(&county_registrar, "escalation").await?, 0);
    assert_eq!(alerts(&clerk, "escalation").await?, 0);
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "case", "action": "deadline_escalated" }),
    )
    .await;

    Ok(())
}

/// A transfer's first step is due in 14 days and its supervisors are registrars, as its case type
/// says in `case_type_steps` and `case_types` (B5.2).
#[laravel::test]
async fn a_step_deadline_and_its_supervisors_come_from_the_case_type(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let registrar = officer("REG", Some(JUBA)).await?;
    let planner = officer("SMA", Some(JUBA)).await?;
    let case = NewCase {
        case_type: "transfer",
        jurisdiction_path: JUBA,
        parcel_id: None,
        applicant_ref: Some("Seller 4"),
        summary: "Sale of a residential plot",
    };
    let Acted::Done(number) = cases::open(&clerk, &Actor::system(), case).await? else {
        panic!("case refused");
    };
    cases::assign(&clerk, &Actor::system(), &number, clerk.id).await?;

    app.travel(13.days());
    assert_eq!(deadlines::sweep().await?.breaches, 0);
    app.travel(2.days());
    assert_eq!(deadlines::sweep().await?.breaches, 1);

    assert_eq!(alerts(&clerk, "breach").await?, 1);
    assert_eq!(alerts(&registrar, "breach").await?, 1);
    assert_eq!(alerts(&planner, "breach").await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_completed_step_is_never_breached(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = held_case(&clerk).await?;
    cases::advance(&clerk, &Actor::system(), &number, "Forms complete").await?;

    app.travel(31.days());
    deadlines::sweep().await?;

    app.assert_database_has("case_steps", json!({ "step": "intake", "breached_at": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_window_that_runs_out_tells_the_holder_without_a_breach(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let registrar = officer("REG", Some("ces")).await?;
    let number = held_case(&clerk).await?;
    start(&clerk, &number, "occupant_notice", &laravel::time::today().to_string()).await?;

    app.travel(8.days());
    let swept = deadlines::sweep().await?;

    assert_eq!((swept.closings, swept.breaches), (1, 0));
    assert_eq!(alerts(&clerk, "closed").await?, 1);
    assert_eq!(alerts(&registrar, "closed").await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_unmet_duty_is_breached(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let registrar = officer("REG", Some("ces")).await?;
    let number = held_case(&clerk).await?;
    cases::advance(&clerk, &Actor::system(), &number, "Forms complete").await?;
    start(
        &clerk,
        &number,
        "compensation_payment",
        &laravel::time::today().to_string(),
    )
    .await?;

    app.travel(61.days());
    deadlines::sweep().await?;

    app.assert_database_has(
        "deadline_alerts",
        json!({ "kind": "breach", "subject": "compensation_payment" }),
    )
    .await;
    assert!(alerts(&registrar, "breach").await? >= 1);

    Ok(())
}

#[laravel::test]
async fn an_officer_reads_only_their_own_alerts(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let colleague = officer("CLA", Some(JUBA)).await?;
    held_case(&clerk).await?;
    app.travel(31.days());
    deadlines::sweep().await?;
    let alert_id = laravel::db::query!("SELECT id FROM deadline_alerts LIMIT 1")
        .scalar::<i64>()
        .await?
        .expect("alert");

    app.get("/deadline-alerts")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .component("Deadlines/Alerts")
        .has_count("alerts", 1)
        .equals("alerts.0.kind", "breach")
        .equals("alerts.0.subject", "intake");
    app.get("/deadline-alerts")
        .acting_as(&colleague)
        .await
        .assert_inertia()
        .has_count("alerts", 0);
    app.patch(format!("/deadline-alerts/{alert_id}"))
        .acting_as(&colleague)
        .await
        .assert_not_found();
    app.patch(format!("/deadline-alerts/{alert_id}"))
        .acting_as(&clerk)
        .await
        .assert_redirect();

    app.assert_database_missing("deadline_alerts", json!({ "id": alert_id, "read_at": null }))
        .await;

    Ok(())
}
