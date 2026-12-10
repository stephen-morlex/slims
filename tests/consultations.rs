mod support;

use app::actions::cases::{self, Acted, NewCase};
use app::actions::consultations::{self, Attendance, Meeting, Notice, Objection, Signatory};
use app::actions::parcels;
use app::models::User;
use app::support::actor::Actor;
use laravel::testing::prelude::*;
use support::{admin_unit, officer, parcel, square};

const JUBA: &str = "ces.juba";

async fn units() -> laravel::Result<()> {
    admin_unit("ces", "state").await?;
    admin_unit(JUBA, "county").await
}

async fn days_ago(days: i32) -> laravel::Result<String> {
    Ok(
        laravel::db::query!("SELECT ((now() AT TIME ZONE 'UTC')::date - {days})::text")
            .scalar::<String>()
            .await?
            .expect("date"),
    )
}

/// An allocation of a small free plot in Juba, opened and held by the clerk.
async fn allocation(clerk: &User) -> laravel::Result<String> {
    let plot = parcel(square(1.0));
    parcels::record(&plot, None).await?;
    let case = NewCase {
        case_type: "allocation",
        jurisdiction_path: JUBA,
        parcel_id: Some(&plot.parcel_id),
        applicant_ref: Some("Applicant 4"),
        summary: "Allocation of a residential plot",
    };
    let Acted::Done(number) = cases::open(clerk, &Actor::system(), case).await? else {
        panic!("case refused");
    };

    Ok(number)
}

async fn schedule(clerk: &User, number: &str, given: &str, planned: &str) -> laravel::Result<Acted> {
    let methods = ["board".to_string(), "announcement".to_string()];
    let notice = Notice {
        agenda: "Allocation of the plot by the old market",
        place: "Gemmaiza primary school",
        planned_on: planned,
        notice_given_on: given,
        notice_methods: &methods,
        notice_text: "The community is invited to a meeting on the allocation.",
    };

    consultations::schedule(clerk, &Actor::system(), number, notice).await
}

async fn scheduled(clerk: &User, number: &str) -> laravel::Result<i64> {
    let (given, planned) = (days_ago(10).await?, days_ago(2).await?);

    match schedule(clerk, number, &given, &planned).await? {
        Acted::Done(id) => Ok(id.parse().expect("consultation id")),
        Acted::Refused(reason) => panic!("notice refused: {reason}"),
    }
}

async fn hold(clerk: &User, number: &str, id: i64, held_on: &str) -> laravel::Result<Acted> {
    let attendance = [
        Attendance {
            role: "community_member".into(),
            women: 14,
            men: 19,
        },
        Attendance {
            role: "youth".into(),
            women: 4,
            men: 6,
        },
        Attendance {
            role: "traditional_authority".into(),
            women: 0,
            men: 1,
        },
    ];
    let meeting = Meeting {
        held_on,
        chaired_by: "Chief Lado",
        minutes: "The applicant explained the use; the community agreed subject to a footpath.",
        attendance: &attendance,
    };

    consultations::record_meeting(clerk, &Actor::system(), number, id, meeting).await
}

async fn sign(clerk: &User, number: &str, id: i64, mark: &str, witness: Option<&str>) -> laravel::Result<Acted> {
    let signatory = Signatory {
        name: "Mary Keji",
        role: "women_group",
        gender: "female",
        mark,
        witnessed_by: witness,
    };

    consultations::add_signatory(clerk, &Actor::system(), number, id, signatory).await
}

async fn object(clerk: &User, number: &str, id: i64) -> laravel::Result<i64> {
    let objection = Objection {
        objector_name: "John Wani",
        objector_gender: "male",
        grounds: "The plot blocks the footpath to the borehole",
        raised_on: &days_ago(2).await?,
    };
    let Acted::Done(objection) = consultations::raise_objection(clerk, &Actor::system(), number, id, objection).await?
    else {
        panic!("objection refused");
    };

    Ok(objection.parse().expect("objection id"))
}

fn refused_for(acted: Acted, reason: &str) {
    match acted {
        Acted::Refused(refusal) => assert!(refusal.contains(reason), "{refusal}"),
        Acted::Done(done) => panic!("expected a refusal for {reason}, got {done}"),
    }
}

#[laravel::test]
async fn an_allocation_moves_past_its_consultation_step_only_once_the_record_closes(
    _app: Application,
) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = allocation(&clerk).await?;
    let advance = async || cases::advance(&clerk, &Actor::system(), &number, "Step done").await;
    advance().await?;
    assert_eq!(advance().await?, Acted::Done("consultation".into()));
    refused_for(advance().await?, "not been consulted");

    let id = scheduled(&clerk, &number).await?;
    assert_eq!(
        hold(&clerk, &number, id, &days_ago(2).await?).await?,
        Acted::Done(id.to_string())
    );
    let objection = object(&clerk, &number, id).await?;
    refused_for(
        consultations::close(&clerk, &Actor::system(), &number, id).await?,
        "no one has signed",
    );
    sign(&clerk, &number, id, "thumbprint", Some("Peter Loku")).await?;
    refused_for(
        consultations::close(&clerk, &Actor::system(), &number, id).await?,
        "every objection must be answered",
    );
    refused_for(advance().await?, "not been consulted");

    consultations::answer_objection(
        &clerk,
        &Actor::system(),
        &number,
        id,
        objection,
        "answered",
        "The footpath is kept along the east boundary",
    )
    .await?;
    assert_eq!(
        consultations::close(&clerk, &Actor::system(), &number, id).await?,
        Acted::Done(id.to_string())
    );

    assert_eq!(advance().await?, Acted::Done("decision".into()));
    let case = cases::find(&number).await?.expect("case");
    let consultation = consultations::find(&case, id).await?.expect("consultation");
    assert_eq!((consultation.women, consultation.men), (18, 26));
    assert_eq!(consultation.status, "closed");
    refused_for(hold(&clerk, &number, id, &days_ago(1).await?).await?, "closed");

    Ok(())
}

#[laravel::test]
async fn the_meeting_waits_for_the_notice_period_from_the_rule_set(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = allocation(&clerk).await?;

    refused_for(
        schedule(&clerk, &number, &days_ago(5).await?, &days_ago(1).await?).await?,
        "at least 7 days after notice",
    );
    let (given, planned) = (days_ago(3).await?, days_ago(-4).await?);
    let Acted::Done(id) = schedule(&clerk, &number, &given, &planned).await? else {
        panic!("notice refused");
    };
    let id: i64 = id.parse().expect("id");

    refused_for(
        hold(&clerk, &number, id, &days_ago(1).await?).await?,
        "notice period runs until",
    );
    refused_for(
        schedule(&clerk, &number, &days_ago(20).await?, &days_ago(10).await?).await?,
        "already has a consultation",
    );
    app.assert_database_has(
        "case_deadlines",
        json!({ "period": "consultation_notice", "kind": "window", "rule_set_version": 1 }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_thumbprint_needs_a_witness_and_minutes_are_signed_after_the_meeting(
    _app: Application,
) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = allocation(&clerk).await?;
    let id = scheduled(&clerk, &number).await?;

    refused_for(
        sign(&clerk, &number, id, "signature", None).await?,
        "record the meeting",
    );
    hold(&clerk, &number, id, &days_ago(2).await?).await?;
    refused_for(sign(&clerk, &number, id, "thumbprint", Some("  ")).await?, "witnessed");
    assert!(matches!(
        sign(&clerk, &number, id, "signature", None).await?,
        Acted::Done(_)
    ));

    Ok(())
}

#[laravel::test]
async fn only_officers_who_work_the_case_record_its_consultation(_app: Application) -> laravel::Result<()> {
    units().await?;
    admin_unit("ces.terekeka", "county").await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let outsider = officer("CLA", Some("ces.terekeka")).await?;
    let number = allocation(&clerk).await?;

    refused_for(
        schedule(&outsider, &number, &days_ago(10).await?, &days_ago(2).await?).await?,
        "may not work on this case",
    );

    Ok(())
}

#[laravel::test]
async fn an_officer_gives_notice_and_records_the_meeting_through_the_pages(app: Application) -> laravel::Result<()> {
    units().await?;
    let clerk = officer("CLA", Some(JUBA)).await?;
    let number = allocation(&clerk).await?;
    let (given, planned, held) = (days_ago(10).await?, days_ago(2).await?, days_ago(2).await?);

    app.post(format!("/cases/{number}/consultations"))
        .acting_as(&clerk)
        .json(json!({
            "agenda": "Allocation of the plot by the old market",
            "place": "Gemmaiza primary school",
            "planned_on": planned,
            "notice_given_on": given,
            "notice_methods": ["board", "radio"],
            "notice_text": "The community is invited.",
        }))
        .await
        .assert_redirect();
    let case = cases::find(&number).await?.expect("case");
    let id = consultations::for_case(&case).await?[0].id;

    app.patch(format!("/cases/{number}/consultations/{id}"))
        .acting_as(&clerk)
        .json(json!({
            "held_on": held,
            "chaired_by": "Chief Lado",
            "minutes": "Agreed.",
            "attendance": [{ "role": "community_member", "women": 12, "men": 9 }],
        }))
        .await
        .assert_redirect();
    app.post(format!("/cases/{number}/consultations/{id}/signatories"))
        .acting_as(&clerk)
        .json(json!({ "name": "Mary Keji", "role": "elder", "gender": "female", "mark": "thumbprint" }))
        .await
        .assert_invalid(&["name"]);

    app.get(format!("/cases/{number}/consultations/{id}"))
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .component("Consultations/Show")
        .equals("consultation.status", "held")
        .equals("consultation.women", 12)
        .equals("consultation.notice_methods", "board,radio")
        .has_count("attendance", 1)
        .equals("canWork", true);
    app.get(format!("/cases/{number}"))
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("consultations", 1);
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "case", "entity_id": number, "action": "consultation_recorded" }),
    )
    .await;

    Ok(())
}
