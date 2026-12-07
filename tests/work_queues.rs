mod support;

use app::actions::cases::{self, Acted, NewCase};
use app::actions::{deadlines, parcels};
use app::models::User;
use app::support::actor::Actor;
use laravel::testing::prelude::*;
use support::{admin_unit, officer, parcel, square};

const JUBA: &str = "ces.juba";
const TEREKEKA: &str = "ces.terekeka";

async fn units() -> laravel::Result<()> {
    admin_unit("ces", "state").await?;
    admin_unit(JUBA, "county").await?;
    admin_unit(TEREKEKA, "county").await
}

async fn open_in(clerk: &User, unit: &str, parcel_id: Option<&str>) -> laravel::Result<String> {
    let case = NewCase {
        case_type: "sporadic_registration",
        jurisdiction_path: unit,
        parcel_id,
        applicant_ref: None,
        summary: "Holder applies to register a homestead plot",
    };

    match cases::open(clerk, &Actor::system(), case).await? {
        Acted::Done(number) => Ok(number),
        Acted::Refused(reason) => panic!("case refused: {reason}"),
    }
}

async fn open(clerk: &User) -> laravel::Result<String> {
    open_in(clerk, JUBA, None).await
}

async fn hold(officer: &User, number: &str) -> laravel::Result<()> {
    assert!(matches!(
        cases::assign(officer, &Actor::system(), number, officer.id).await?,
        Acted::Done(_)
    ));

    Ok(())
}

async fn today() -> laravel::Result<String> {
    let now = laravel::now().timestamp();

    Ok(
        laravel::db::query!("SELECT to_char(CAST({now} AS timestamptz) AT TIME ZONE 'UTC', 'YYYY-MM-DD')")
            .scalar::<String>()
            .await?
            .expect("today"),
    )
}

#[laravel::test]
async fn a_queue_holds_my_cases_and_the_unassigned_ones_i_may_work(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let colleague = officer("CLA", Some(JUBA)).await?;
    let neighbour = officer("CLA", Some(TEREKEKA)).await?;
    let mine = open(&clerk).await?;
    hold(&clerk, &mine).await?;
    let unassigned = open(&clerk).await?;
    let theirs = open(&colleague).await?;
    hold(&colleague, &theirs).await?;
    let elsewhere = open_in(&neighbour, TEREKEKA, None).await?;
    let queue_key = format!("CLA@{JUBA}");

    app.get("/work-queue")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .component("WorkQueue/Index")
        .has_count("queues", 1)
        .equals("queues.0.key", queue_key.as_str())
        .has_count("items", 2)
        .equals("items.0.number", mine.as_str())
        .equals("items.0.section", "mine")
        .equals("items.0.next_subject", "step")
        .equals("items.0.overdue", false)
        .equals("items.0.queues.0", queue_key.as_str())
        .equals("items.1.number", unassigned.as_str())
        .equals("items.1.section", "unassigned");

    app.get("/work-queue")
        .acting_as(&neighbour)
        .await
        .assert_inertia()
        .has_count("items", 1)
        .equals("items.0.number", elsewhere.as_str());

    app.post(format!("/cases/{unassigned}/assignment"))
        .acting_as(&colleague)
        .form([("assignee_id", colleague.id.to_string())])
        .await
        .assert_redirect();

    app.get("/work-queue")
        .acting_as(&colleague)
        .await
        .assert_inertia()
        .has_count("items", 2)
        .equals("items.0.number", unassigned.as_str())
        .equals("items.0.section", "mine")
        .equals("items.1.number", theirs.as_str())
        .equals("items.1.section", "mine");
    app.get("/work-queue")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("items", 1);

    Ok(())
}

#[laravel::test]
async fn overdue_cases_come_first_then_the_nearest_deadline(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let late = open(&clerk).await?;
    app.travel(31.days());
    let later = open(&clerk).await?;
    let noticed = open(&clerk).await?;
    let began_on = today().await?;
    assert!(matches!(
        deadlines::start(&clerk, &Actor::system(), &noticed, "occupant_notice", &began_on).await?,
        Acted::Done(_)
    ));

    app.get("/work-queue")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("items", 3)
        .equals("items.0.number", late.as_str())
        .equals("items.0.overdue", true)
        .equals("items.1.number", noticed.as_str())
        .equals("items.1.next_subject", "occupant_notice")
        .equals("items.1.overdue", false)
        .equals("items.1.due_soon", false)
        .equals("items.2.number", later.as_str())
        .equals("items.2.next_subject", "step");

    app.travel(5.days());

    app.get("/work-queue")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .equals("items.1.number", noticed.as_str())
        .equals("items.1.due_soon", true);

    Ok(())
}

#[laravel::test]
async fn declaring_a_conflict_releases_the_case_to_colleagues(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let colleague = officer("CLA", Some(JUBA)).await?;
    let number = open(&clerk).await?;
    hold(&clerk, &number).await?;

    app.get("/work-queue")
        .acting_as(&colleague)
        .await
        .assert_inertia()
        .has_count("items", 0);

    app.post(format!("/cases/{number}/conflict-declarations"))
        .acting_as(&clerk)
        .form([("reason", "The applicant is my brother")])
        .await
        .assert_redirect();

    assert_eq!(cases::find(&number).await?.expect("case").assignee_id, None);
    app.get("/work-queue")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("items", 0);
    app.get("/work-queue")
        .acting_as(&colleague)
        .await
        .assert_inertia()
        .has_count("items", 1)
        .equals("items.0.section", "unassigned");

    Ok(())
}

#[laravel::test]
async fn a_proposed_decision_waits_for_a_confirming_officer(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let registrar = officer("REG", Some("ces")).await?;
    let plot = parcel(square(0.0));
    parcels::record(&plot, None).await?;
    let number = open_in(&clerk, JUBA, Some(&plot.parcel_id)).await?;
    for note in ["Forms complete", "Boundary walked with neighbours"] {
        assert!(matches!(
            cases::advance(&clerk, &Actor::system(), &number, note).await?,
            Acted::Done(_)
        ));
    }
    assert!(matches!(
        cases::propose(&clerk, &Actor::system(), &number, "granted", "Undisputed occupation").await?,
        Acted::Done(_)
    ));

    app.get("/work-queue")
        .acting_as(&registrar)
        .await
        .assert_inertia()
        .has_count("items", 1)
        .equals("items.0.number", number.as_str())
        .equals("items.0.section", "confirm")
        .equals("items.0.queues.0", "REG@ces");
    app.get("/work-queue")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("items", 0);

    Ok(())
}

#[laravel::test]
async fn an_administrator_has_no_queue(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let admin = officer("ADM", None).await?;
    open(&clerk).await?;

    app.get("/work-queue")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("queues", 0)
        .has_count("items", 0);

    Ok(())
}
