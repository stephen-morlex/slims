mod support;

use std::collections::BTreeMap;

use app::actions::decisions::{self, Decided};
use app::actions::rule_sets::{self, Proposal};
use app::support::actor::Actor;
use laravel::testing::prelude::*;
use support::officer;

#[laravel::test]
async fn a_declared_officer_cannot_decide_the_case(app: Application) -> laravel::Result<()> {
    let proposer = officer("LC", None).await?;
    let relative = officer("LC", None).await?;
    let values: BTreeMap<String, f64> = land_rules::PARAMETERS
        .iter()
        .map(|parameter| (parameter.key.to_string(), parameter.min))
        .collect();
    let effective_from = laravel::now().plus(1.day()).timestamp();
    let Proposal::Proposed {
        rule_set_id,
        decision_id,
    } = rule_sets::propose(&proposer, &Actor::system(), effective_from, "Gazette", &values).await?
    else {
        panic!("expected a proposal");
    };

    app.post(format!("/cases/rule_set:{rule_set_id}/conflict-declarations"))
        .acting_as(&relative)
        .form([("reason", "The proposer is my brother"), ("party_ref", "")])
        .await
        .assert_redirect();

    let decided = decisions::decide(&relative, &Actor::system(), &decision_id, true, "Fine").await?;

    assert!(matches!(decided, Decided::Refused(reason) if reason.contains("conflict")));
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "case", "action": "conflict_declared" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_declaration_needs_a_reason(app: Application) -> laravel::Result<()> {
    let clerk = officer("CLA", None).await?;

    app.post("/cases/ALLOC-7/conflict-declarations")
        .acting_as(&clerk)
        .form([("reason", "")])
        .await
        .assert_invalid(&["reason"]);

    Ok(())
}
