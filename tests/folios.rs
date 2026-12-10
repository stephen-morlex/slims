mod support;

use app::actions::{parcel_locks, parcels};
use app::support::actor::Actor;
use ladm_domain::{LandEvent, Party, PartyType, Transfer};
use laravel::testing::prelude::*;
use support::{OFFICE, Tablet, bundle, officer, ownership, parcel, square};

const OWN_OFFICE: &str = "test-county";

async fn recorded_parcel(offset: f64) -> laravel::Result<String> {
    let land = parcel(square(offset));
    parcels::record(&land, None).await?;

    Ok(land.parcel_id)
}

async fn lock(parcel_id: &str) -> laravel::Result<()> {
    parcel_locks::acquire(&Actor::system(), parcel_id, OWN_OFFICE, "REG-CASE").await?;

    Ok(())
}

async fn party(app: &Application, clerk: &app::models::User, form: &[(&str, &str)]) -> String {
    app.post("/parties")
        .acting_as(clerk)
        .form(form.to_vec())
        .await
        .assert_redirect();
    let name = form.iter().find(|(field, _)| *field == "name").expect("a name").1;

    laravel::db::query!("SELECT id::text FROM parties WHERE name = {name}")
        .scalar::<String>()
        .await
        .unwrap()
        .expect("the party was recorded")
}

async fn citizen(app: &Application, clerk: &app::models::User, name: &str, national_id: &str) -> String {
    party(
        app,
        clerk,
        &[
            ("party_type", "person"),
            ("name", name),
            ("nationality", "SS"),
            ("national_id", national_id),
        ],
    )
    .await
}

async fn post_bundle(app: &Application, body: String) -> laravel::testing::TestResponse {
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(body)
        .await
}

async fn folio_of(parcel_id: &str) -> String {
    laravel::db::query!("SELECT id::text FROM folios WHERE parcel_id = CAST({parcel_id} AS uuid)")
        .scalar::<String>()
        .await
        .unwrap()
        .expect("the parcel has a folio")
}

async fn register(
    app: &Application,
    registrar: &app::models::User,
    parcel_id: &str,
    right_type: &str,
    party: &str,
) -> laravel::testing::TestResponse {
    register_with(app, registrar, parcel_id, right_type, party, &[]).await
}

/// Registers an entry with its terms (B4.5), such as a lease's dates or a caveat's reason.
async fn register_with(
    app: &Application,
    registrar: &app::models::User,
    parcel_id: &str,
    right_type: &str,
    party: &str,
    terms: &[(&str, &str)],
) -> laravel::testing::TestResponse {
    let mut form = vec![("right_type", right_type), ("party", party)];
    form.extend_from_slice(terms);

    app.post(format!("/parcels/{parcel_id}/rights"))
        .acting_as(registrar)
        .form(form)
        .await
}

const TEN_YEARS: [(&str, &str); 2] = [("starts_on", "2027-01-01"), ("ends_on", "2037-01-01")];

#[laravel::test]
async fn the_first_right_opens_the_folio(app: Application) -> laravel::Result<()> {
    let registrar = officer("REG", None).await?;
    let holder = citizen(&app, &registrar, "Achol Deng", "SS-100").await;
    let parcel_id = recorded_parcel(0.0).await?;
    lock(&parcel_id).await?;

    let response = register(&app, &registrar, &parcel_id, "customary_ownership", "SS-100").await;
    let folio_id = folio_of(&parcel_id).await;
    response.assert_redirect_to(format!("/folios/{folio_id}"));

    let number = format!("F-{}", parcel_id.replace('-', "")[..10].to_uppercase());
    app.assert_database_has("folios", json!({ "id": folio_id, "number": number, "status": "open" }))
        .await;
    app.assert_database_has(
        "rights",
        json!({ "folio_id": folio_id, "party_ref": holder, "right_type": "customary_ownership", "priority": 1 }),
    )
    .await;
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "parcel", "entity_id": parcel_id, "action": "right_registered" }),
    )
    .await;
    assert!(!parcel_locks::is_held_by(&parcel_id, OWN_OFFICE).await?);

    app.get(format!("/folios/{folio_id}"))
        .acting_as(&registrar)
        .await
        .assert_inertia()
        .component("Folios/Show")
        .equals("folio.number", number.as_str())
        .equals("entries.0.party_name", "Achol Deng")
        .equals("lockHeld", false);

    app.get(format!("/parcels/{parcel_id}"))
        .acting_as(&registrar)
        .await
        .assert_inertia()
        .equals("folioId", folio_id.as_str());

    Ok(())
}

#[laravel::test]
async fn encumbrances_follow_in_order_of_registration(app: Application) -> laravel::Result<()> {
    let registrar = officer("REG", None).await?;
    citizen(&app, &registrar, "Ladu Wani", "SS-200").await;
    citizen(&app, &registrar, "Juba Lenders", "SS-201").await;
    party(
        &app,
        &registrar,
        &[
            ("party_type", "company"),
            ("name", "Nile Trading"),
            ("nationality", "KE"),
        ],
    )
    .await;
    let parcel_id = recorded_parcel(0.0).await?;

    lock(&parcel_id).await?;
    register(&app, &registrar, &parcel_id, "freehold", "SS-200")
        .await
        .assert_redirect();
    let freehold = laravel::db::query!("SELECT id::text FROM rights WHERE right_type = 'freehold'")
        .scalar::<String>()
        .await?
        .unwrap();
    let nile_trading = laravel::db::query!("SELECT id::text FROM parties WHERE name = 'Nile Trading'")
        .scalar::<String>()
        .await?
        .unwrap();

    for (right_type, holder, terms) in [
        ("mortgage", "SS-201", vec![("parent_right_id", freehold.as_str())]),
        ("lease", nile_trading.as_str(), TEN_YEARS.to_vec()),
        ("caveat", "SS-201", vec![("reason", "Lender's claim pending in court")]),
    ] {
        lock(&parcel_id).await?;
        register_with(&app, &registrar, &parcel_id, right_type, holder, &terms)
            .await
            .assert_redirect();
    }
    let folio_id = folio_of(&parcel_id).await;

    app.get(format!("/folios/{folio_id}"))
        .acting_as(&registrar)
        .await
        .assert_inertia()
        .has_count("entries", 4)
        .equals("entries.0.right_type", "freehold")
        .equals("entries.0.is_ownership_class", true)
        .equals("entries.1.right_type", "mortgage")
        .equals("entries.1.priority", 2)
        .equals("entries.2.right_type", "lease")
        .equals("entries.2.party_name", "Nile Trading")
        .equals("entries.3.right_type", "caveat")
        .equals("entries.3.priority", 4);

    app.get("/folios?q=ladu")
        .acting_as(&registrar)
        .await
        .assert_inertia()
        .component("Folios/Index")
        .has_count("folios", 1)
        .equals("folios.0.holders", "Ladu Wani")
        .equals("folios.0.live_encumbrances", 3);

    Ok(())
}

#[laravel::test]
async fn an_entry_needs_the_office_to_hold_the_lock(app: Application) -> laravel::Result<()> {
    let registrar = officer("REG", None).await?;
    citizen(&app, &registrar, "Achol Deng", "SS-100").await;
    let parcel_id = recorded_parcel(0.0).await?;

    register(&app, &registrar, &parcel_id, "freehold", "SS-100")
        .await
        .assert_invalid(&["right_type"]);
    app.assert_database_count("folios", 0).await;
    app.assert_database_count("sync_outbox", 2).await;

    Ok(())
}

#[laravel::test]
async fn parties_must_be_able_to_hold_the_right(app: Application) -> laravel::Result<()> {
    let registrar = officer("REG", None).await?;
    let foreigner = party(
        &app,
        &registrar,
        &[("party_type", "person"), ("name", "Jane Okello"), ("nationality", "UG")],
    )
    .await;
    let community = party(&app, &registrar, &[("party_type", "community"), ("name", "Gemmaiza")]).await;
    let parcel_id = recorded_parcel(0.0).await?;
    lock(&parcel_id).await?;

    register(&app, &registrar, &parcel_id, "freehold", &foreigner)
        .await
        .assert_invalid(&["party"]);
    register(&app, &registrar, &parcel_id, "customary_ownership", &community)
        .await
        .assert_invalid(&["party"]);
    register(&app, &registrar, &parcel_id, "customary_ownership", "nobody")
        .await
        .assert_invalid(&["party"]);
    app.assert_database_count("rights", 0).await;

    register_with(&app, &registrar, &parcel_id, "lease", &foreigner, &TEN_YEARS)
        .await
        .assert_redirect();
    app.assert_database_has("rights", json!({ "party_ref": foreigner, "right_type": "lease" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_device_grant_to_a_non_citizen_owner_is_rejected(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let land = parcel(square(0.0));
    let foreigner = laravel::str::uuid().to_string();
    let captured = tablet.seal(LandEvent::PartyRecorded(Party {
        party_id: foreigner.clone(),
        party_type: PartyType::Person,
        name: "Jane Okello".into(),
        gender: None,
        nationality: Some("UG".into()),
        national_id: None,
        registration_number: None,
    }));
    post_bundle(&app, bundle(&[tablet.record(&land), captured]))
        .await
        .assert_ok()
        .assert_json(json!({ "accepted": 2 }));
    parcel_locks::acquire(&Actor::system(), &land.parcel_id, OFFICE, "REG-1").await?;

    post_bundle(&app, bundle(&[tablet.seal(ownership(&land.parcel_id, &foreigner))]))
        .await
        .assert_ok()
        .assert_json(json!({
            "rejected": [{ "reason": "a non-citizen may hold land only by lease, never freehold or customary ownership" }]
        }));
    app.assert_database_count("folios", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_transfer_keeps_the_old_entry_and_adds_the_new_one_last(app: Application) -> laravel::Result<()> {
    let registrar = officer("REG", None).await?;
    let mut tablet = Tablet::enrolled().await?;
    let land = parcel(square(0.0));
    post_bundle(&app, bundle(&[tablet.record(&land)])).await.assert_ok();
    parcel_locks::acquire(&Actor::system(), &land.parcel_id, OFFICE, "REG-1").await?;
    let grant = ownership(&land.parcel_id, "party-akol");
    let LandEvent::RightGranted(granted) = &grant else {
        unreachable!()
    };
    let rrr_id = granted.rrr_id.clone();
    post_bundle(&app, bundle(&[tablet.seal(grant.clone())]))
        .await
        .assert_ok();

    parcel_locks::acquire(&Actor::system(), &land.parcel_id, OFFICE, "REG-2").await?;
    let transfer = LandEvent::RightTransferred(Transfer {
        rrr_id: rrr_id.clone(),
        parcel_id: land.parcel_id.clone(),
        new_rrr_id: laravel::str::uuid().to_string(),
        to_party_ref: "party-deng".into(),
    });
    post_bundle(&app, bundle(&[tablet.seal(transfer)]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [] }));
    let folio_id = folio_of(&land.parcel_id).await;

    app.get(format!("/folios/{folio_id}"))
        .acting_as(&registrar)
        .await
        .assert_inertia()
        .has_count("entries", 2)
        .equals("entries.0.party_ref", "party-akol")
        .equals("entries.0.status", "ended")
        .equals("entries.1.party_ref", "party-deng")
        .equals("entries.1.priority", 2)
        .equals("entries.1.status", "live");
    let ended_at = laravel::db::query!("SELECT ended_at::text FROM rights WHERE id = CAST({rrr_id} AS uuid)")
        .scalar::<String>()
        .await?;
    assert!(ended_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_closed_folio_takes_no_new_entries(app: Application) -> laravel::Result<()> {
    let registrar = officer("REG", None).await?;
    citizen(&app, &registrar, "Achol Deng", "SS-100").await;
    let parcel_id = recorded_parcel(0.0).await?;
    lock(&parcel_id).await?;
    register(&app, &registrar, &parcel_id, "freehold", "SS-100")
        .await
        .assert_redirect();
    laravel::db::query!(
        "UPDATE folios SET status = 'closed', closed_at = now() WHERE parcel_id = CAST({parcel_id} AS uuid)"
    )
    .update()
    .await?;

    lock(&parcel_id).await?;
    register(&app, &registrar, &parcel_id, "easement", "SS-100")
        .await
        .assert_invalid(&["right_type"]);
    app.assert_database_count("rights", 1).await;

    Ok(())
}

#[laravel::test]
async fn only_registrars_enter_rights_and_auditors_only_read(app: Application) -> laravel::Result<()> {
    let registrar = officer("REG", None).await?;
    let surveyor = officer("SUR", None).await?;
    let auditor = officer("AUD", None).await?;
    let outsider = officer("ADM", None).await?;
    citizen(&app, &registrar, "Achol Deng", "SS-100").await;
    let parcel_id = recorded_parcel(0.0).await?;
    lock(&parcel_id).await?;

    register(&app, &surveyor, &parcel_id, "freehold", "SS-100")
        .await
        .assert_forbidden();
    register(&app, &auditor, &parcel_id, "freehold", "SS-100")
        .await
        .assert_forbidden();
    register(&app, &registrar, &parcel_id, "freehold", "SS-100")
        .await
        .assert_redirect();
    let folio_id = folio_of(&parcel_id).await;

    app.get(format!("/folios/{folio_id}"))
        .acting_as(&auditor)
        .await
        .assert_inertia()
        .equals("canRegister", false);
    app.get("/folios").acting_as(&outsider).await.assert_forbidden();
    app.get(format!("/folios/{folio_id}"))
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    Ok(())
}
