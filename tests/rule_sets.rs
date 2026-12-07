mod support;

use std::collections::BTreeMap;

use app::actions::decisions::{self, Decided};
use app::actions::rule_sets::{self, Proposal};
use app::support::actor::Actor;
use laravel::testing::prelude::*;
use support::officer;

fn values(ceiling: f64) -> BTreeMap<String, f64> {
    BTreeMap::from([
        ("ministry_approval_feddans".to_string(), ceiling),
        ("overlap_tolerance_m2".to_string(), 5.0),
        ("parcel_lock_minutes".to_string(), 60.0),
        ("dormant_account_days".to_string(), 60.0),
        ("deadline_reminder_days".to_string(), 3.0),
        ("deadline_escalation_days".to_string(), 7.0),
        ("period_public_display_days".to_string(), 30.0),
        ("period_allocation_notice_days".to_string(), 30.0),
        ("period_consultation_notice_days".to_string(), 7.0),
        ("period_occupant_notice_days".to_string(), 7.0),
        ("period_written_notice_months".to_string(), 1.0),
        ("period_lease_remedy_days".to_string(), 30.0),
        ("period_appeal_months".to_string(), 12.0),
        ("period_irregular_allocation_months".to_string(), 12.0),
        ("period_compensation_payment_days".to_string(), 60.0),
    ])
}

fn tomorrow() -> laravel::time::Timestamp {
    laravel::now().plus(1.day()).timestamp()
}

#[laravel::test]
async fn the_starting_rule_set_is_in_force(_app: Application) -> laravel::Result<()> {
    let rules = rule_sets::current().await?;

    assert_eq!(rules.version, 1);
    assert!(rules.thresholds().needs_ministry_approval(251.0));

    Ok(())
}

#[laravel::test]
async fn a_rule_set_takes_effect_after_a_second_officer_approves_it(app: Application) -> laravel::Result<()> {
    let proposer = officer("LC", None).await?;
    let approver = officer("LC", None).await?;
    let Proposal::Proposed { decision_id, .. } = rule_sets::propose(
        &proposer,
        &Actor::system(),
        tomorrow(),
        "Gazette 12/2027",
        &values(200.0),
    )
    .await?
    else {
        panic!("expected a proposal");
    };

    assert_eq!(
        decisions::decide(&approver, &Actor::system(), &decision_id, true, "Matches the gazette").await?,
        Decided::Approved
    );
    assert_eq!(rule_sets::current().await?.version, 1, "not in force before its date");

    app.travel(2.days());
    let rules = rule_sets::current().await?;
    assert_eq!(rules.version, 2);
    assert!(rules.thresholds().needs_ministry_approval(201.0));

    Ok(())
}

#[laravel::test]
async fn the_proposer_cannot_approve_their_own_rule_set(_app: Application) -> laravel::Result<()> {
    let proposer = officer("LC", None).await?;
    let Proposal::Proposed { decision_id, .. } = rule_sets::propose(
        &proposer,
        &Actor::system(),
        tomorrow(),
        "Gazette 12/2027",
        &values(200.0),
    )
    .await?
    else {
        panic!("expected a proposal");
    };

    let decided = decisions::decide(&proposer, &Actor::system(), &decision_id, true, "Looks right").await?;

    assert!(matches!(decided, Decided::Refused(reason) if reason.contains("proposed")));

    Ok(())
}

#[laravel::test]
async fn a_rule_set_cannot_take_effect_in_the_past(app: Application) -> laravel::Result<()> {
    let proposer = officer("LC", None).await?;
    let approver = officer("LC", None).await?;
    let yesterday = laravel::now().minus(1.day()).timestamp();

    let refused = rule_sets::propose(&proposer, &Actor::system(), yesterday, "Gazette", &values(200.0)).await?;
    assert!(matches!(refused, Proposal::Refused(_)));

    let Proposal::Proposed { decision_id, .. } =
        rule_sets::propose(&proposer, &Actor::system(), tomorrow(), "Gazette", &values(200.0)).await?
    else {
        panic!("expected a proposal");
    };
    app.travel(3.days());

    let late = decisions::decide(&approver, &Actor::system(), &decision_id, true, "Late approval").await?;
    assert!(matches!(late, Decided::Refused(reason) if reason.contains("past")));

    Ok(())
}

#[laravel::test]
async fn only_commission_officers_propose_rule_sets(_app: Application) -> laravel::Result<()> {
    let registrar = officer("AUD", None).await?;

    let refused = rule_sets::propose(&registrar, &Actor::system(), tomorrow(), "Gazette", &values(200.0)).await?;

    assert!(matches!(refused, Proposal::Refused(_)));

    Ok(())
}

#[laravel::test]
async fn a_rule_set_is_proposed_and_approved_over_http(app: Application) -> laravel::Result<()> {
    let proposer = officer("LC", None).await?;
    let approver = officer("LC", None).await?;
    let effective_from = tomorrow().to_string();

    app.post("/rule-sets")
        .acting_as(&proposer)
        .json(json!({ "effective_from": effective_from, "gazette_ref": "Gazette 3/2027", "values": values(300.0) }))
        .await
        .assert_redirect();

    let decision_id = rule_sets::all().await?[0].decision_id.clone().unwrap();
    app.post(format!("/decisions/{decision_id}/outcome"))
        .acting_as(&approver)
        .json(json!({ "approve": true, "reasons": "Checked against the gazette" }))
        .await
        .assert_redirect();

    app.assert_database_has(
        "decisions",
        json!({ "id": decision_id, "outcome": "approved", "decided_by": approver.id }),
    )
    .await;
    app.assert_database_has("rule_sets", json!({ "status": "published", "version": 2 }))
        .await;

    Ok(())
}
