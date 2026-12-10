mod support;

use app::actions::parcel_locks;
use app::support::actor::Actor;
use ladm_domain::{
    Application as LandApplication, ApplicationKind, Cancellation, Consultation, ConsultationOutcome, LandEvent,
    LockGrant, Restriction, RestrictionKind, Transfer,
};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use support::{OFFICE, Tablet, bundle, ownership, parcel, square};

async fn post_bundle(app: &Application, body: String) -> TestResponse {
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(body)
        .await
}

#[laravel::test]
async fn low_risk_events_are_accepted_offline(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let land = parcel(square(0.0));
    let envelopes = [
        tablet.record(&land),
        tablet.seal(LandEvent::ApplicationSubmitted(LandApplication {
            application_id: laravel::str::uuid().to_string(),
            kind: ApplicationKind::Registration,
            applicant_ref: "party-akol".into(),
            parcel_id: Some(land.parcel_id.clone()),
            unit_path: "ces.terekeka.gemmaiza".into(),
        })),
        tablet.seal(LandEvent::ConsultationHeld(Consultation {
            consultation_id: laravel::str::uuid().to_string(),
            parcel_id: land.parcel_id.clone(),
            community_ref: "gemmaiza".into(),
            attendees: 42,
            outcome: ConsultationOutcome::Agreed,
            minutes_sha256: None,
        })),
    ];

    post_bundle(&app, bundle(&envelopes))
        .await
        .assert_ok()
        .assert_json(json!({ "accepted": 3, "rejected": [], "conflicts": [] }));
    app.assert_database_has("sync_inbox", json!({ "sequence": 3, "outcome": "applied" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_transfer_ends_the_old_right_under_the_lock(app: Application) -> laravel::Result<()> {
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

    let transfer = LandEvent::RightTransferred(Transfer {
        rrr_id: rrr_id.clone(),
        parcel_id: land.parcel_id.clone(),
        new_rrr_id: laravel::str::uuid().to_string(),
        to_party_ref: "party-deng".into(),
    });
    post_bundle(&app, bundle(&[tablet.seal(transfer.clone())]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [{ "reason": "the office holds no lock on this parcel" }] }));

    parcel_locks::acquire(&Actor::system(), &land.parcel_id, OFFICE, "REG-2").await?;
    post_bundle(&app, bundle(&[tablet.seal(transfer)]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [] }));

    app.assert_database_has("rights", json!({ "id": rrr_id, "status": "ended" }))
        .await;
    app.assert_database_has("rights", json!({ "party_ref": "party-deng", "status": "live" }))
        .await;
    assert!(!parcel_locks::is_held_by(&land.parcel_id, OFFICE).await?);

    Ok(())
}

#[laravel::test]
async fn a_caveat_and_a_cancellation_need_the_lock(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let land = parcel(square(0.0));
    post_bundle(&app, bundle(&[tablet.record(&land)])).await.assert_ok();

    parcel_locks::acquire(&Actor::system(), &land.parcel_id, OFFICE, "CRT-1").await?;
    let caveat_id = laravel::str::uuid().to_string();
    let caveat = tablet.seal(LandEvent::RestrictionRegistered(Restriction {
        rrr_id: caveat_id.clone(),
        parcel_id: land.parcel_id.clone(),
        kind: RestrictionKind::Caveat,
        party_ref: "party-ayen".into(),
        terms: ladm_domain::Terms {
            reason: Some("Objection lodged at the payam office".into()),
            ..Default::default()
        },
    }));
    post_bundle(&app, bundle(&[caveat]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [] }));

    parcel_locks::acquire(&Actor::system(), &land.parcel_id, OFFICE, "CRT-2").await?;
    let cancellation = tablet.seal(LandEvent::RightCancelled(Cancellation {
        rrr_id: caveat_id.clone(),
        parcel_id: land.parcel_id.clone(),
        reason: "Caveat withdrawn".into(),
    }));
    post_bundle(&app, bundle(&[cancellation]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [] }));

    app.assert_database_has(
        "rights",
        json!({ "id": caveat_id, "right_type": "caveat", "status": "ended" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_tablet_cannot_issue_a_lock(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let land = parcel(square(0.0));
    let recorded = tablet.record(&land);
    let forged = tablet.seal(LandEvent::LockGranted(LockGrant {
        lock_id: laravel::str::uuid().to_string(),
        parcel_id: land.parcel_id.clone(),
        office_id: OFFICE.into(),
        case_ref: "FORGED".into(),
        expires_at: "2030-01-01T00:00:00Z".into(),
    }));

    post_bundle(&app, bundle(&[recorded, forged]))
        .await
        .assert_ok()
        .assert_json(json!({
            "rejected": [{ "sequence": 2, "reason": "only a higher tier issues locks, rule sets and decisions" }],
        }));
    assert!(!parcel_locks::is_held_by(&land.parcel_id, OFFICE).await?);

    Ok(())
}
