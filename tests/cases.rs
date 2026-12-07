mod support;

use app::actions::cases::{self, Acted, NewCase};
use app::actions::decisions::{self, Decided};
use app::actions::{coi, parcels};
use app::models::User;
use app::support::actor::Actor;
use laravel::testing::prelude::*;
use support::{admin_unit, officer, parcel, square};

const JUBA: &str = "ces.juba";

async fn units() -> laravel::Result<()> {
    admin_unit("ces", "state").await?;
    admin_unit(JUBA, "county").await?;
    admin_unit("ces.terekeka", "county").await
}

async fn open(clerk: &User) -> laravel::Result<String> {
    let plot = parcel(square(0.0));
    parcels::record(&plot, None).await?;
    let case = NewCase {
        case_type: "sporadic_registration",
        jurisdiction_path: JUBA,
        parcel_id: Some(&plot.parcel_id),
        applicant_ref: Some("Applicant 17"),
        summary: "Holder applies to register a homestead plot",
    };

    match cases::open(clerk, &Actor::system(), case).await? {
        Acted::Done(number) => Ok(number),
        Acted::Refused(reason) => panic!("case refused: {reason}"),
    }
}

/// Moves a fresh case through intake and verification to its decision step.
async fn at_decision_step(clerk: &User) -> laravel::Result<String> {
    let number = open(clerk).await?;
    for note in ["Forms complete", "Boundary walked with neighbours"] {
        assert!(matches!(
            cases::advance(clerk, &Actor::system(), &number, note).await?,
            Acted::Done(_)
        ));
    }

    Ok(number)
}

async fn propose(clerk: &User, number: &str) -> laravel::Result<String> {
    match cases::propose(
        clerk,
        &Actor::system(),
        number,
        "granted",
        "Undisputed occupation since 2009",
    )
    .await?
    {
        Acted::Done(decision_id) => Ok(decision_id),
        Acted::Refused(reason) => panic!("proposal refused: {reason}"),
    }
}

#[laravel::test]
async fn an_officer_opens_a_case_at_its_first_step(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;

    app.post("/cases")
        .acting_as(&clerk)
        .form([
            ("case_type", "sporadic_registration"),
            ("jurisdiction_path", JUBA),
            ("parcel_id", ""),
            ("applicant_ref", "Applicant 17"),
            ("summary", "Holder applies at the desk"),
        ])
        .await
        .assert_redirect();

    app.assert_database_has(
        "cases",
        json!({ "case_type": "sporadic_registration", "current_step": "intake", "status": "open", "rule_set_version": 1 }),
    )
    .await;
    app.assert_database_has("case_steps", json!({ "step": "intake" })).await;
    app.assert_database_has("audit_events", json!({ "entity_type": "case", "action": "opened" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_officer_cannot_open_a_case_outside_their_jurisdiction(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some("ces.terekeka")).await?;

    app.post("/cases")
        .acting_as(&clerk)
        .form([
            ("case_type", "sporadic_registration"),
            ("jurisdiction_path", JUBA),
            ("summary", "Holder applies at the desk"),
        ])
        .await
        .assert_invalid(&["case_type"]);

    app.assert_database_count("cases", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_case_closes_when_a_second_officer_confirms_its_decision(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let registrar = officer("REG", Some("ces")).await?;
    let number = at_decision_step(&clerk).await?;
    let decision_id = propose(&clerk, &number).await?;

    app.post(format!("/decisions/{decision_id}/outcome"))
        .acting_as(&registrar)
        .form([("approve", "true"), ("reasons", "Verified on the ground")])
        .await
        .assert_redirect();

    let case = cases::find(&number).await?.expect("case");
    assert_eq!(case.status, "closed");
    assert_eq!(case.decision.as_deref(), Some("granted"));
    assert_eq!(case.decided_by_name.as_deref(), Some(registrar.name.as_str()));
    assert_eq!(case.reasons.as_deref(), Some("Verified on the ground"));
    assert_eq!(case.decision_rule_set_version, Some(1));

    app.get(format!("/cases/{number}"))
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .component("Cases/Show")
        .equals("case.decision", "granted")
        .equals("case.decided_by_name", registrar.name.as_str())
        .equals("can.work", false);

    Ok(())
}

#[laravel::test]
async fn the_proposer_cannot_confirm_their_own_decision(_app: Application) -> laravel::Result<()> {
    units().await?;
    let registrar = officer("REG", Some("ces")).await?;
    let number = at_decision_step(&registrar).await?;
    let decision_id = propose(&registrar, &number).await?;

    let decided = decisions::decide(&registrar, &Actor::system(), &decision_id, true, "Looks right").await?;

    assert!(matches!(decided, Decided::Refused(reason) if reason.contains("proposed")));
    assert_eq!(cases::find(&number).await?.expect("case").status, "open");

    Ok(())
}

#[laravel::test]
async fn a_rejected_proposal_returns_the_case_for_a_fresh_one(_app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let registrar = officer("REG", Some("ces")).await?;
    let number = at_decision_step(&clerk).await?;
    let decision_id = propose(&clerk, &number).await?;

    let decided = decisions::decide(&registrar, &Actor::system(), &decision_id, false, "Neighbour objects").await?;

    assert_eq!(decided, Decided::Rejected);
    let case = cases::find(&number).await?.expect("case");
    assert_eq!((case.status.as_str(), case.current_step.as_str()), ("open", "decision"));
    assert_eq!(case.decision_id, None);
    propose(&clerk, &number).await?;

    Ok(())
}

#[laravel::test]
async fn a_declared_officer_can_neither_hold_nor_decide_the_case(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let relative = officer("REG", Some("ces")).await?;
    let number = at_decision_step(&clerk).await?;
    let decision_id = propose(&clerk, &number).await?;

    app.post(format!("/cases/{number}/conflict-declarations"))
        .acting_as(&relative)
        .form([("reason", "The applicant is my cousin"), ("party_ref", "")])
        .await
        .assert_redirect();

    let assigned = cases::assign(&clerk, &Actor::system(), &number, relative.id).await?;
    assert!(matches!(assigned, Acted::Refused(reason) if reason.contains("conflict")));
    let decided = decisions::decide(&relative, &Actor::system(), &decision_id, true, "Fine").await?;
    assert!(matches!(decided, Decided::Refused(reason) if reason.contains("conflict")));
    app.get(format!("/cases/{number}"))
        .acting_as(&relative)
        .await
        .assert_inertia()
        .equals("conflicted", true)
        .equals("can.decide", false);

    Ok(())
}

#[laravel::test]
async fn only_the_officer_holding_the_case_completes_its_step(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let colleague = officer("CLA", Some(JUBA)).await?;
    let number = open(&clerk).await?;

    app.post(format!("/cases/{number}/assignment"))
        .acting_as(&clerk)
        .form([("assignee_id", clerk.id.to_string())])
        .await
        .assert_redirect();
    app.post(format!("/cases/{number}/steps"))
        .acting_as(&colleague)
        .form([("note", "Done")])
        .await
        .assert_invalid(&["note"]);
    app.post(format!("/cases/{number}/steps"))
        .acting_as(&clerk)
        .form([("note", "Forms complete")])
        .await
        .assert_redirect();

    let case = cases::find(&number).await?.expect("case");
    assert_eq!(case.current_step, "verification");
    assert_eq!(case.assignee_id, Some(clerk.id as i64));
    app.assert_database_has("case_steps", json!({ "step": "intake", "note": "Forms complete" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_case_cannot_be_decided_before_its_decision_step(_app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = open(&clerk).await?;

    let proposed = cases::propose(&clerk, &Actor::system(), &number, "granted", "Early").await?;

    assert!(matches!(proposed, Acted::Refused(reason) if reason.contains("decision step")));

    Ok(())
}

#[laravel::test]
async fn a_step_past_its_deadline_is_overdue(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = open(&clerk).await?;

    assert!(!cases::find(&number).await?.expect("case").overdue);
    app.travel(31.days());
    assert!(cases::find(&number).await?.expect("case").overdue);

    Ok(())
}

#[laravel::test]
async fn officers_see_only_cases_in_their_jurisdictions(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let outsider = officer("CLA", Some("ces.terekeka")).await?;
    let admin = officer("ADM", None).await?;
    let number = open(&clerk).await?;

    app.get("/cases")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .component("Cases/Index")
        .equals("cases.0.number", number.as_str());
    app.get("/cases")
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .has_count("cases", 0);
    app.get(format!("/cases/{number}"))
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.get(format!("/cases/{number}"))
        .acting_as(&admin)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_conflict_declaration_is_recorded_against_the_case_number(_app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = open(&clerk).await?;

    coi::declare(&clerk, &Actor::system(), &number, None, "My land neighbours it").await?;

    let advanced = cases::advance(&clerk, &Actor::system(), &number, "Forms complete").await?;
    assert!(matches!(advanced, Acted::Refused(reason) if reason.contains("may not work")));

    Ok(())
}
