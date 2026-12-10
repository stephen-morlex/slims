mod support;

use app::actions::case_types;
use app::actions::cases::{self, Acted, NewCase};
use app::actions::{coi, parcels, protected_layers};
use app::models::User;
use app::support::actor::Actor;
use laravel::testing::prelude::*;
use support::{admin_unit, officer, parcel, square};

const JUBA: &str = "ces.juba";

/// A stock route running north through the middle of `square(0.0)`.
const STOCK_ROUTE: &str = r#"{ "type": "FeatureCollection", "features": [
    { "type": "Feature",
      "properties": { "code": "sr-1", "kind": "stock_route", "name_en": "Stock route", "buffer_m": 15 },
      "geometry": { "type": "LineString", "coordinates": [[31.58045, 4.84], [31.58045, 4.86]] } }
] }"#;

async fn units() -> laravel::Result<()> {
    admin_unit("ces", "state").await?;
    admin_unit(JUBA, "county").await
}

/// A recorded parcel `offset` squares east of the test point.
async fn plot(offset: f64) -> laravel::Result<String> {
    let plot = parcel(square(offset));
    parcels::record(&plot, None).await?;

    Ok(plot.parcel_id)
}

async fn open(officer: &User, case_type: &str, parcel_id: Option<&str>) -> laravel::Result<String> {
    let case = NewCase {
        case_type,
        jurisdiction_path: JUBA,
        parcel_id,
        applicant_ref: Some("Applicant 9"),
        summary: "Case opened for a guard test",
    };

    match cases::open(officer, &Actor::system(), case).await? {
        Acted::Done(number) => Ok(number),
        Acted::Refused(reason) => panic!("case refused: {reason}"),
    }
}

async fn advance(officer: &User, number: &str) -> laravel::Result<Acted> {
    cases::advance(officer, &Actor::system(), number, "Step done").await
}

async fn live_ownership(parcel_id: &str, party_ref: &str) -> laravel::Result<()> {
    let (id, folio_id) = (laravel::str::uuid().to_string(), laravel::str::uuid().to_string());

    laravel::db::query!(
        "INSERT INTO folios (id, number, parcel_id)
         VALUES (CAST({folio_id} AS uuid), 'F-' || {folio_id}, CAST({parcel_id} AS uuid))"
    )
    .insert()
    .await?;
    laravel::db::query!(
        "INSERT INTO rights (id, parcel_id, party_ref, right_type, is_ownership_class, folio_id, priority)
         VALUES (CAST({id} AS uuid), CAST({parcel_id} AS uuid), {party_ref}, 'customary_ownership', true,
                 CAST({folio_id} AS uuid), 1)"
    )
    .insert()
    .await?;

    Ok(())
}

fn refused_for(acted: Acted, expected: &str) {
    assert!(
        matches!(&acted, Acted::Refused(reason) if reason.contains(expected)),
        "expected a refusal for `{expected}`, got {acted:?}"
    );
}

#[laravel::test]
async fn the_five_case_types_are_seeded_with_ordered_guarded_steps(_app: Application) -> laravel::Result<()> {
    let types = case_types::current().await?;

    let codes: Vec<&str> = types.iter().map(|case_type| case_type.code.as_str()).collect();
    assert_eq!(
        codes,
        [
            "sporadic_registration",
            "transfer",
            "allocation",
            "spatial_conflict",
            "correction"
        ]
    );
    let registration = &types[0];
    assert_eq!(registration.version, 1);
    assert_eq!(registration.name_ar, "تسجيل فردي");
    let steps: Vec<&str> = registration.steps.iter().map(|step| step.step.as_str()).collect();
    assert_eq!(steps, ["intake", "verification", "decision"]);
    assert_eq!(
        registration.steps[1].guards,
        ["protected_layer_clear", "no_live_ownership"]
    );
    for step in types.iter().flat_map(|case_type| &case_type.steps) {
        assert!(
            step.guards
                .iter()
                .all(|guard| land_rules::Guard::named(guard).is_some())
        );
    }

    Ok(())
}

#[laravel::test]
async fn a_step_on_a_parcel_held_for_the_plc_does_not_close(app: Application) -> laravel::Result<()> {
    units().await?;
    protected_layers::import(STOCK_ROUTE).await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let parcel_id = plot(0.0).await?;
    let number = open(&clerk, "sporadic_registration", Some(&parcel_id)).await?;
    advance(&clerk, &number).await?;

    refused_for(advance(&clerk, &number).await?, "held for the Payam Land Council");

    assert_eq!(cases::find(&number).await?.expect("case").current_step, "verification");
    let case = cases::find(&number).await?.expect("case");
    let verification = cases::steps(&case).await?.pop().expect("open step");
    assert_eq!(verification.rule_set_version, Some(1));
    let outcomes: serde_json::Value = serde_json::from_str(&verification.guard_outcomes.expect("outcomes"))?;
    assert_eq!(outcomes[0]["guard"], "protected_layer_clear");
    assert_eq!(outcomes[0]["passed"], false);
    assert_eq!(outcomes[1]["guard"], "no_live_ownership");
    assert_eq!(outcomes[1]["passed"], true);

    laravel::db::query!("UPDATE protected_layer_conflicts SET status = 'resolved'")
        .update()
        .await?;
    assert_eq!(advance(&clerk, &number).await?, Acted::Done("decision".into()));
    app.assert_database_has("case_steps", json!({ "step": "verification", "rule_set_version": 1 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_parcel_that_already_has_an_owner_does_not_pass_registration(_app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let parcel_id = plot(1.0).await?;
    live_ownership(&parcel_id, "party-a").await?;
    let number = open(&clerk, "sporadic_registration", Some(&parcel_id)).await?;
    advance(&clerk, &number).await?;

    refused_for(advance(&clerk, &number).await?, "already has a live ownership right");

    Ok(())
}

#[laravel::test]
async fn a_parcel_guard_needs_a_parcel_on_the_case(_app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = open(&clerk, "sporadic_registration", None).await?;

    assert_eq!(advance(&clerk, &number).await?, Acted::Done("verification".into()));
    refused_for(advance(&clerk, &number).await?, "names no parcel");

    Ok(())
}

#[laravel::test]
async fn a_transfer_needs_a_second_officer_to_verify_it(_app: Application) -> laravel::Result<()> {
    units().await?;
    let registrar = officer("REG", Some(JUBA)).await?;
    let second = officer("REG", Some(JUBA)).await?;
    let parcel_id = plot(1.0).await?;
    live_ownership(&parcel_id, "seller").await?;
    let number = open(&registrar, "transfer", Some(&parcel_id)).await?;
    advance(&registrar, &number).await?;

    refused_for(advance(&registrar, &number).await?, "a second officer");
    assert_eq!(advance(&second, &number).await?, Acted::Done("decision".into()));

    let unowned = plot(2.0).await?;
    let nothing_to_move = open(&registrar, "transfer", Some(&unowned)).await?;
    advance(&registrar, &nothing_to_move).await?;
    refused_for(
        advance(&second, &nothing_to_move).await?,
        "no live ownership right to transfer",
    );

    Ok(())
}

#[laravel::test]
async fn only_the_steps_roles_may_close_it(_app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let parcel_id = plot(1.0).await?;
    let number = open(&clerk, "transfer", Some(&parcel_id)).await?;
    advance(&clerk, &number).await?;

    refused_for(advance(&clerk, &number).await?, "close this step");

    Ok(())
}

#[laravel::test]
async fn an_allocation_over_the_ministry_threshold_is_held_at_assessment(_app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let large = parcel("POLYGON((31.7 4.9,31.71 4.9,31.71 4.91,31.7 4.91,31.7 4.9))".to_string());
    parcels::record(&large, None).await?;
    let small = plot(1.0).await?;
    let held = open(&clerk, "allocation", Some(&large.parcel_id)).await?;
    let clear = open(&clerk, "allocation", Some(&small)).await?;
    advance(&clerk, &held).await?;
    advance(&clerk, &clear).await?;

    refused_for(advance(&clerk, &held).await?, "needs Ministry approval");
    assert_eq!(advance(&clerk, &clear).await?, Acted::Done("consultation".into()));

    Ok(())
}

#[laravel::test]
async fn a_decision_cannot_be_proposed_once_an_earlier_officer_declares_a_conflict(
    _app: Application,
) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let colleague = officer("CLA", Some(JUBA)).await?;
    let parcel_id = plot(1.0).await?;
    let number = open(&clerk, "sporadic_registration", Some(&parcel_id)).await?;
    advance(&clerk, &number).await?;
    advance(&colleague, &number).await?;

    coi::declare(&clerk, &Actor::system(), &number, None, "The applicant is my brother").await?;

    let proposed = cases::propose(&colleague, &Actor::system(), &number, "granted", "Clear").await?;
    refused_for(proposed, "declared a conflict of interest");

    Ok(())
}

#[laravel::test]
async fn a_case_keeps_the_type_version_it_opened_under(_app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let parcel_id = plot(1.0).await?;
    let before = open(&clerk, "sporadic_registration", Some(&parcel_id)).await?;

    laravel::db::query!(
        "INSERT INTO case_types (code, version, name_en, name_ar, officers, approvers)
         VALUES ('sporadic_registration', 2, 'Sporadic registration', 'تسجيل فردي', ARRAY['CLA', 'REG'], ARRAY['REG'])"
    )
    .insert()
    .await?;
    laravel::db::query!(
        "INSERT INTO case_type_steps (code, version, position, step, roles, deadline_days)
         VALUES ('sporadic_registration', 2, 1, 'intake', ARRAY['CLA', 'REG'], 7),
                ('sporadic_registration', 2, 2, 'decision', ARRAY['CLA', 'REG'], 7)"
    )
    .insert()
    .await?;
    let after = open(&clerk, "sporadic_registration", Some(&parcel_id)).await?;

    assert_eq!(cases::find(&before).await?.expect("case").case_type_version, 1);
    assert_eq!(cases::find(&after).await?.expect("case").case_type_version, 2);
    assert_eq!(advance(&clerk, &before).await?, Acted::Done("verification".into()));
    assert_eq!(advance(&clerk, &after).await?, Acted::Done("decision".into()));

    Ok(())
}

#[laravel::test]
async fn administrators_read_the_case_types_page(app: Application) -> laravel::Result<()> {
    let admin = officer("ADM", None).await?;
    let clerk = officer("CLA", None).await?;

    app.get("/case-types")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/CaseTypes")
        .has_count("caseTypes", 5)
        .equals("caseTypes.0.code", "sporadic_registration")
        .equals("caseTypes.0.steps.1.guards.0", "protected_layer_clear")
        .has_count("guards", 7);
    app.get("/case-types").acting_as(&clerk).await.assert_forbidden();

    Ok(())
}
