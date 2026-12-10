mod support;

use app::actions::rights::{self, Changed, Locks};
use app::actions::{parcel_locks, parcels};
use app::models::User;
use app::support::actor::Actor;
use ladm_domain::Cancellation;
use laravel::testing::prelude::*;
use support::{officer, parcel, square};

const OWN_OFFICE: &str = "test-county";

async fn recorded_parcel() -> laravel::Result<String> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;

    Ok(land.parcel_id)
}

async fn lock(parcel_id: &str) -> laravel::Result<()> {
    parcel_locks::acquire(&Actor::system(), parcel_id, OWN_OFFICE, "REG-CASE").await?;

    Ok(())
}

async fn citizen(app: &Application, registrar: &User, name: &str, national_id: &str) {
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

/// Takes the parcel lock and enters a right with its terms on the parcel's folio.
async fn enter(
    app: &Application,
    registrar: &User,
    parcel_id: &str,
    right_type: &str,
    terms: &[(&str, &str)],
) -> laravel::Result<laravel::testing::TestResponse> {
    lock(parcel_id).await?;
    let mut form = vec![("right_type", right_type), ("party", "SS-300")];
    form.extend_from_slice(terms);

    Ok(app
        .post(format!("/parcels/{parcel_id}/rights"))
        .acting_as(registrar)
        .form(form)
        .await)
}

async fn right_id(right_type: &str) -> laravel::Result<String> {
    Ok(laravel::db::query!(
        "SELECT id::text FROM rights WHERE right_type = {right_type} ORDER BY priority DESC LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .expect("the right was registered"))
}

async fn refusal(response: laravel::testing::TestResponse, field: &str) {
    response.assert_invalid(&[field]);
}

async fn setup(app: &Application) -> laravel::Result<(User, String)> {
    let registrar = officer("REG", None).await?;
    citizen(app, &registrar, "Wani Lado", "SS-300").await;

    Ok((registrar, recorded_parcel().await?))
}

#[laravel::test]
async fn a_lease_is_registered_with_its_term_and_rent(app: Application) -> laravel::Result<()> {
    let (registrar, parcel_id) = setup(&app).await?;

    enter(
        &app,
        &registrar,
        &parcel_id,
        "lease",
        &[
            ("starts_on", "2027-01-01"),
            ("ends_on", "2076-12-31"),
            ("annual_rent", "1200.50"),
        ],
    )
    .await?
    .assert_redirect();

    let folio_id = laravel::db::query!("SELECT folio_id::text FROM rights WHERE right_type = 'lease'")
        .scalar::<String>()
        .await?
        .expect("folio");
    app.get(format!("/folios/{folio_id}"))
        .acting_as(&registrar)
        .await
        .assert_inertia()
        .equals("entries.0.right_type", "lease")
        .equals("entries.0.starts_on", "2027-01-01")
        .equals("entries.0.ends_on", "2076-12-31")
        .equals("entries.0.annual_rent", 1200.5);

    Ok(())
}

#[laravel::test]
async fn a_lease_needs_a_term_of_at_most_99_years(app: Application) -> laravel::Result<()> {
    let (registrar, parcel_id) = setup(&app).await?;

    for terms in [
        vec![("starts_on", "2027-01-01")],
        vec![("starts_on", "2027-01-01"), ("ends_on", "2126-01-02")],
        vec![("starts_on", "2027-01-01"), ("ends_on", "2026-06-01")],
        vec![("starts_on", "2027-02-30"), ("ends_on", "2030-01-01")],
    ] {
        refusal(
            enter(&app, &registrar, &parcel_id, "lease", &terms).await?,
            "right_type",
        )
        .await;
    }
    refusal(
        enter(
            &app,
            &registrar,
            &parcel_id,
            "lease",
            &[
                ("starts_on", "2027-01-01"),
                ("ends_on", "2030-01-01"),
                ("annual_rent", "lots"),
            ],
        )
        .await?,
        "annual_rent",
    )
    .await;
    app.assert_database_count("rights", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_sublease_lies_within_its_head_lease(app: Application) -> laravel::Result<()> {
    let (registrar, parcel_id) = setup(&app).await?;
    enter(
        &app,
        &registrar,
        &parcel_id,
        "lease",
        &[("starts_on", "2027-01-01"), ("ends_on", "2047-01-01")],
    )
    .await?
    .assert_redirect();
    let head = right_id("lease").await?;

    refusal(
        enter(
            &app,
            &registrar,
            &parcel_id,
            "sublease",
            &[("starts_on", "2030-01-01"), ("ends_on", "2035-01-01")],
        )
        .await?,
        "right_type",
    )
    .await;
    refusal(
        enter(
            &app,
            &registrar,
            &parcel_id,
            "sublease",
            &[
                ("starts_on", "2030-01-01"),
                ("ends_on", "2050-01-01"),
                ("parent_right_id", &head),
            ],
        )
        .await?,
        "right_type",
    )
    .await;
    enter(
        &app,
        &registrar,
        &parcel_id,
        "sublease",
        &[
            ("starts_on", "2030-01-01"),
            ("ends_on", "2035-01-01"),
            ("parent_right_id", &head),
        ],
    )
    .await?
    .assert_redirect();

    app.assert_database_has("rights", json!({ "right_type": "sublease", "parent_right_id": head }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_sublease_of_a_usufruct_runs_at_most_three_years(app: Application) -> laravel::Result<()> {
    let (registrar, parcel_id) = setup(&app).await?;
    enter(&app, &registrar, &parcel_id, "usufruct", &[("starts_on", "2027-01-01")])
        .await?
        .assert_redirect();
    let usufruct = right_id("usufruct").await?;

    refusal(
        enter(
            &app,
            &registrar,
            &parcel_id,
            "sublease",
            &[
                ("starts_on", "2028-01-01"),
                ("ends_on", "2032-01-01"),
                ("parent_right_id", &usufruct),
            ],
        )
        .await?,
        "right_type",
    )
    .await;
    enter(
        &app,
        &registrar,
        &parcel_id,
        "sublease",
        &[
            ("starts_on", "2028-01-01"),
            ("ends_on", "2031-01-01"),
            ("parent_right_id", &usufruct),
        ],
    )
    .await?
    .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_mortgage_encumbers_a_live_ownership_or_lease(app: Application) -> laravel::Result<()> {
    let (registrar, parcel_id) = setup(&app).await?;
    enter(&app, &registrar, &parcel_id, "easement", &[])
        .await?
        .assert_redirect();
    let easement = right_id("easement").await?;

    refusal(
        enter(&app, &registrar, &parcel_id, "mortgage", &[]).await?,
        "right_type",
    )
    .await;
    refusal(
        enter(
            &app,
            &registrar,
            &parcel_id,
            "mortgage",
            &[("parent_right_id", &easement)],
        )
        .await?,
        "right_type",
    )
    .await;

    enter(&app, &registrar, &parcel_id, "freehold", &[])
        .await?
        .assert_redirect();
    let freehold = right_id("freehold").await?;
    enter(
        &app,
        &registrar,
        &parcel_id,
        "mortgage",
        &[("parent_right_id", &freehold)],
    )
    .await?
    .assert_redirect();

    app.assert_database_has(
        "rights",
        json!({ "right_type": "mortgage", "parent_right_id": freehold, "priority": 3 }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_caveat_blocks_changes_until_it_is_lifted(app: Application) -> laravel::Result<()> {
    let (registrar, parcel_id) = setup(&app).await?;
    enter(&app, &registrar, &parcel_id, "freehold", &[])
        .await?
        .assert_redirect();
    let freehold = right_id("freehold").await?;

    refusal(enter(&app, &registrar, &parcel_id, "caveat", &[]).await?, "right_type").await;
    enter(
        &app,
        &registrar,
        &parcel_id,
        "caveat",
        &[("reason", "Objection to the boundary")],
    )
    .await?
    .assert_redirect();
    let caveat = right_id("caveat").await?;

    refusal(
        enter(
            &app,
            &registrar,
            &parcel_id,
            "mortgage",
            &[("parent_right_id", &freehold)],
        )
        .await?,
        "right_type",
    )
    .await;
    enter(&app, &registrar, &parcel_id, "court_order", &[])
        .await?
        .assert_redirect();

    lock(&parcel_id).await?;
    let cancel_owner = Cancellation {
        rrr_id: freehold.clone(),
        parcel_id: parcel_id.clone(),
        reason: "Surrendered".into(),
    };
    assert!(matches!(
        rights::cancel(&cancel_owner, OWN_OFFICE, Locks::Enforce).await?,
        Changed::Refused(reason) if reason.contains("caveat")
    ));

    let lift = Cancellation {
        rrr_id: caveat,
        parcel_id: parcel_id.clone(),
        reason: "Objection withdrawn".into(),
    };
    assert_eq!(rights::cancel(&lift, OWN_OFFICE, Locks::Enforce).await?, Changed::Done);
    enter(
        &app,
        &registrar,
        &parcel_id,
        "mortgage",
        &[("parent_right_id", &freehold)],
    )
    .await?
    .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_caveat_stops_blocking_when_it_expires(app: Application) -> laravel::Result<()> {
    let (registrar, parcel_id) = setup(&app).await?;
    let now = laravel::now().timestamp();
    let expiry = laravel::db::query!(
        "SELECT to_char((CAST({now} AS timestamptz) + interval '30 days') AT TIME ZONE 'UTC', 'YYYY-MM-DD')"
    )
    .scalar::<String>()
    .await?
    .expect("a date");
    enter(
        &app,
        &registrar,
        &parcel_id,
        "caveat",
        &[("reason", "Pending succession"), ("ends_on", &expiry)],
    )
    .await?
    .assert_redirect();
    let lease = [("starts_on", "2030-01-01"), ("ends_on", "2040-01-01")];

    refusal(
        enter(&app, &registrar, &parcel_id, "lease", &lease).await?,
        "right_type",
    )
    .await;
    app.travel(31.days());
    enter(&app, &registrar, &parcel_id, "lease", &lease)
        .await?
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_lease_leaves_room_for_one_live_owner_only(app: Application) -> laravel::Result<()> {
    let (registrar, parcel_id) = setup(&app).await?;
    enter(&app, &registrar, &parcel_id, "freehold", &[])
        .await?
        .assert_redirect();
    enter(
        &app,
        &registrar,
        &parcel_id,
        "lease",
        &[("starts_on", "2027-01-01"), ("ends_on", "2037-01-01")],
    )
    .await?
    .assert_redirect();

    refusal(
        enter(&app, &registrar, &parcel_id, "customary_ownership", &[]).await?,
        "right_type",
    )
    .await;
    app.assert_database_count("rights", 2).await;

    Ok(())
}
