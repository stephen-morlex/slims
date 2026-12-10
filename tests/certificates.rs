mod support;

use app::actions::{documents, parcel_locks, parcels};
use app::support::actor::Actor;
use laravel::storage;
use laravel::testing::prelude::*;
use support::{officer, parcel, square};

async fn recorded_parcel() -> laravel::Result<String> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;

    Ok(land.parcel_id)
}

async fn citizen(app: &Application, registrar: &app::models::User, name: &str, national_id: &str) {
    app.post("/parties")
        .acting_as(registrar)
        .form([
            ("party_type", "person"),
            ("name", name),
            ("nationality", "SS"),
            ("national_id", national_id),
        ])
        .await
        .assert_redirect();
}

async fn register(app: &Application, registrar: &app::models::User, parcel_id: &str, right_type: &str, party: &str) {
    register_with(app, registrar, parcel_id, right_type, party, &[]).await;
}

/// Registers an entry with the terms its type needs (B4.5).
async fn register_with(
    app: &Application,
    registrar: &app::models::User,
    parcel_id: &str,
    right_type: &str,
    party: &str,
    terms: &[(&str, &str)],
) {
    let mut form = vec![("right_type", right_type), ("party", party)];
    form.extend_from_slice(terms);

    parcel_locks::acquire(&Actor::system(), parcel_id, "test-county", "REG-CASE")
        .await
        .unwrap();
    app.post(format!("/parcels/{parcel_id}/rights"))
        .acting_as(registrar)
        .form(form)
        .await
        .assert_redirect();
}

async fn folio_of(parcel_id: &str) -> String {
    laravel::db::query!("SELECT id::text FROM folios WHERE parcel_id = CAST({parcel_id} AS uuid)")
        .scalar::<String>()
        .await
        .unwrap()
        .expect("the parcel has a folio")
}

async fn print(
    app: &Application,
    registrar: &app::models::User,
    folio_id: &str,
    reason: &str,
) -> laravel::testing::TestResponse {
    app.post(format!("/folios/{folio_id}/certificates"))
        .acting_as(registrar)
        .form([("reason", reason)])
        .await
}

async fn latest_certificate(folio_id: &str) -> (String, String, String) {
    let row = laravel::db::query!(
        "SELECT id::text AS id, number, verification_token FROM certificates
         WHERE folio_id = CAST({folio_id} AS uuid) ORDER BY issued_at DESC, copy DESC LIMIT 1"
    )
    .select_one()
    .await
    .unwrap()
    .expect("a certificate was printed");

    (
        row.try_get("id").unwrap(),
        row.try_get("number").unwrap(),
        row.try_get("verification_token").unwrap(),
    )
}

/// A registered freehold with a mortgage on it, ready to certify.
async fn mortgaged_freehold(app: &Application, registrar: &app::models::User) -> laravel::Result<String> {
    citizen(app, registrar, "Ladu Wani", "SS-200").await;
    citizen(app, registrar, "Juba Lenders", "SS-201").await;
    let parcel_id = recorded_parcel().await?;
    register(app, registrar, &parcel_id, "freehold", "SS-200").await;
    let freehold = entry_of(&parcel_id, "freehold").await;
    let charged = [("parent_right_id", freehold.as_str())];
    register_with(app, registrar, &parcel_id, "mortgage", "SS-201", &charged).await;

    Ok(folio_of(&parcel_id).await)
}

#[laravel::test]
async fn a_registrar_prints_a_title_with_a_qr_code(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let registrar = officer("REG", None).await?;
    let folio_id = mortgaged_freehold(&app, &registrar).await?;

    let response = print(&app, &registrar, &folio_id, "").await;
    let (certificate_id, number, token) = latest_certificate(&folio_id).await;
    response.assert_redirect_to(format!("/certificates/{certificate_id}"));

    assert_eq!(number, format!("TC-TEST-COUNTY-{}-000001", laravel::now().year()));
    app.assert_database_has(
        "certificates",
        json!({ "id": certificate_id, "copy": 1, "kind": "title" }),
    )
    .await;
    app.assert_database_has(
        "documents",
        json!({ "doc_type": "certificate", "mime_type": "application/json" }),
    )
    .await;
    app.assert_database_has("audit_events", json!({ "action": "certificate_issued" }))
        .await;

    app.get(format!("/certificates/{certificate_id}"))
        .acting_as(&registrar)
        .await
        .assert_ok()
        .assert_see(&number)
        .assert_see("Certificate of title")
        .assert_see_in_order(&[
            "Proprietorship",
            "Ladu Wani",
            "Encumbrances",
            "Mortgage",
            "Juba Lenders",
        ])
        .assert_see_html("<svg")
        .assert_see(&format!("/verify/{token}"));

    app.get(format!("/verify/{token}"))
        .await
        .assert_ok()
        .assert_see("This certificate is genuine and current.")
        .assert_see("Ladu Wani");

    app.get(format!("/folios/{folio_id}"))
        .acting_as(&registrar)
        .await
        .assert_inertia()
        .equals("canIssue", true)
        .equals("certificates.0.number", number.as_str());

    Ok(())
}

#[laravel::test]
async fn a_reprint_is_a_marked_duplicate_that_voids_the_earlier_copy(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let registrar = officer("REG", None).await?;
    let folio_id = mortgaged_freehold(&app, &registrar).await?;
    print(&app, &registrar, &folio_id, "").await.assert_redirect();
    let (_, number, first_token) = latest_certificate(&folio_id).await;

    print(&app, &registrar, &folio_id, "").await.assert_invalid(&["reason"]);
    app.assert_database_count("certificates", 1).await;

    print(&app, &registrar, &folio_id, "original lost in a flood")
        .await
        .assert_redirect();
    let (duplicate_id, duplicate_number, second_token) = latest_certificate(&folio_id).await;
    assert_eq!(duplicate_number, number);
    app.assert_database_has(
        "certificates",
        json!({ "id": duplicate_id, "copy": 2, "reason": "original lost in a flood" }),
    )
    .await;

    app.get(format!("/certificates/{duplicate_id}"))
        .acting_as(&registrar)
        .await
        .assert_see("Duplicate, copy 2");
    app.get(format!("/verify/{first_token}"))
        .await
        .assert_see("Replaced by a later copy");
    app.get(format!("/verify/{second_token}"))
        .await
        .assert_see("This certificate is genuine and current.");

    Ok(())
}

#[laravel::test]
async fn a_change_to_the_register_supersedes_the_certificate(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let registrar = officer("REG", None).await?;
    let folio_id = mortgaged_freehold(&app, &registrar).await?;
    let parcel_id: String =
        laravel::db::query!("SELECT parcel_id::text FROM folios WHERE id = CAST({folio_id} AS uuid)")
            .scalar()
            .await?
            .unwrap();
    print(&app, &registrar, &folio_id, "").await.assert_redirect();
    let (_, first_number, first_token) = latest_certificate(&folio_id).await;

    let reason = [("reason", "Loan in dispute")];
    register_with(&app, &registrar, &parcel_id, "caveat", "SS-201", &reason).await;

    app.get(format!("/verify/{first_token}"))
        .await
        .assert_see("Superseded: the register has changed");

    print(&app, &registrar, &folio_id, "").await.assert_redirect();
    let (_, second_number, _) = latest_certificate(&folio_id).await;
    assert_ne!(second_number, first_number);
    assert!(second_number.ends_with("-000002"));

    Ok(())
}

#[laravel::test]
async fn customary_ownership_gets_a_customary_certificate(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let registrar = officer("REG", None).await?;
    citizen(&app, &registrar, "Achol Deng", "SS-100").await;
    let parcel_id = recorded_parcel().await?;
    register(&app, &registrar, &parcel_id, "customary_ownership", "SS-100").await;
    let folio_id = folio_of(&parcel_id).await;

    print(&app, &registrar, &folio_id, "").await.assert_redirect();
    let (certificate_id, number, _) = latest_certificate(&folio_id).await;

    assert!(number.starts_with("CC-"));
    app.get(format!("/certificates/{certificate_id}"))
        .acting_as(&registrar)
        .await
        .assert_see("Certificate of customary ownership")
        .assert_see("None registered");

    Ok(())
}

#[laravel::test]
async fn only_a_folio_with_an_owner_is_certified_and_only_by_a_registrar(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let registrar = officer("REG", None).await?;
    let surveyor = officer("SUR", None).await?;
    citizen(&app, &registrar, "Juba Lenders", "SS-201").await;
    let parcel_id = recorded_parcel().await?;
    register(&app, &registrar, &parcel_id, "easement", "SS-201").await;
    let folio_id = folio_of(&parcel_id).await;

    print(&app, &registrar, &folio_id, "").await.assert_invalid(&["reason"]);
    print(&app, &surveyor, &folio_id, "").await.assert_forbidden();
    app.assert_database_count("certificates", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_tampered_or_unknown_certificate_does_not_verify(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(documents::DISK)?;
    let registrar = officer("REG", None).await?;
    let folio_id = mortgaged_freehold(&app, &registrar).await?;
    print(&app, &registrar, &folio_id, "").await.assert_redirect();
    let (_, number, token) = latest_certificate(&folio_id).await;

    app.get("/verify/not-a-real-code")
        .await
        .assert_ok()
        .assert_see("No certificate matches this code.");

    let path: String = laravel::db::query!(
        "SELECT d.path FROM documents d JOIN certificates c ON c.document_id = d.id WHERE c.number = {number}"
    )
    .scalar()
    .await?
    .unwrap();
    disk.put(&path, b"{\"holders\": []}").await?;

    app.get(format!("/verify/{token}"))
        .await
        .assert_see("Record altered")
        .assert_see(&number)
        .assert_dont_see("Ladu Wani");

    Ok(())
}

/// The ID of the parcel's live entry of this type.
async fn entry_of(parcel_id: &str, right_type: &str) -> String {
    laravel::db::query!(
        "SELECT id::text FROM rights
         WHERE parcel_id = CAST({parcel_id} AS uuid) AND right_type = {right_type} AND status = 'live'"
    )
    .scalar::<String>()
    .await
    .unwrap()
    .expect("the entry was registered")
}

#[laravel::test]
async fn a_certificate_prints_the_terms_of_each_encumbrance(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let registrar = officer("REG", None).await?;
    let folio_id = mortgaged_freehold(&app, &registrar).await?;
    let parcel_id: String =
        laravel::db::query!("SELECT parcel_id::text FROM folios WHERE id = CAST({folio_id} AS uuid)")
            .scalar()
            .await?
            .unwrap();
    let lease = [
        ("starts_on", "2027-01-01"),
        ("ends_on", "2047-01-01"),
        ("annual_rent", "1200.5"),
    ];
    register_with(&app, &registrar, &parcel_id, "lease", "SS-201", &lease).await;
    let head = entry_of(&parcel_id, "lease").await;
    let sublease = [
        ("starts_on", "2028-02-03"),
        ("ends_on", "2030-02-03"),
        ("parent_right_id", head.as_str()),
    ];
    register_with(&app, &registrar, &parcel_id, "sublease", "SS-200", &sublease).await;
    let usufruct = [("starts_on", "2027-05-06")];
    register_with(&app, &registrar, &parcel_id, "usufruct", "SS-200", &usufruct).await;
    let caveat = [("reason", "Boundary <b>in dispute</b>"), ("ends_on", "2031-07-08")];
    register_with(&app, &registrar, &parcel_id, "caveat", "SS-201", &caveat).await;

    print(&app, &registrar, &folio_id, "").await.assert_redirect();
    let (certificate_id, _, _) = latest_certificate(&folio_id).await;

    app.get(format!("/certificates/{certificate_id}"))
        .acting_as(&registrar)
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Juba Lenders",
            "(Lender)",
            "Mortgaged right",
            "Entry 1, Freehold",
            "2027-01-01",
            "2047-01-01",
            "1200.50",
            "2028-02-03",
            "2030-02-03",
            "Head right",
            "Entry 3, Lease",
            "2027-05-06",
            "Expires",
            "2031-07-08",
            "Reason",
            "Boundary <b>in dispute</b>",
        ])
        .assert_dont_see_html("<b>in dispute</b>");

    let switched = app.post("/locale").acting_as(&registrar).form([("locale", "ar")]).await;
    app.get(format!("/certificates/{certificate_id}"))
        .acting_as(&registrar)
        .with_cookies_from(&switched)
        .await
        .assert_see_in_order(&["الدائن المرتهن", "الحق المرهون", "الحق الأصلي", "تاريخ الانقضاء", "السبب"]);

    Ok(())
}

#[test]
fn a_record_stored_before_terms_were_printed_still_opens() -> serde_json::Result<()> {
    let line: app::actions::certificates::Line = serde_json::from_value(json!({
        "priority": 2, "right_type": "mortgage", "holder": "Juba Lenders", "registered_at": "2026-12-07T10:00:00Z"
    }))?;

    assert_eq!((line.parent, line.reason), (None, None));

    Ok(())
}
