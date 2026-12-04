mod support;

use std::collections::BTreeMap;

use app::actions::{downstream, forwarding, parcel_locks, parcels};
use ladm_domain::{DecisionNotice, DeviceKind, Enrolment, LandEvent, LockGrant, RuleSetPublication, UpstreamRefusal};
use laravel::http::client;
use laravel::testing::prelude::*;
use signing::DeviceKey;
use support::{Hub, OFFICE, Relay, Tablet, bundle, officer, ownership, parcel, signed, square};
use sync_core::Bundle;

fn hub_lock(parcel_id: &str, office_id: &str) -> LandEvent {
    LandEvent::LockGranted(LockGrant {
        lock_id: laravel::str::uuid().to_string(),
        parcel_id: parcel_id.into(),
        office_id: office_id.into(),
        case_ref: "REG-7".into(),
        expires_at: "2099-01-01T00:00:00Z".into(),
    })
}

#[laravel::test]
async fn the_state_hub_pushes_its_locks_down_the_feed(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let juba = Relay::enrolled("juba-relay", "juba-county").await?;
    signed(
        &app,
        &juba,
        "POST",
        "/api/parcel-locks",
        Some(json!({ "parcel_id": land.parcel_id, "case_ref": "REG-7" })),
    )
    .await
    .assert_status(201);

    app.get("/api/sync/downstream?after=0").await.assert_unauthorized();
    signed(&app, &juba, "GET", "/api/sync/downstream?after=0", None)
        .await
        .assert_ok()
        .assert_json(json!({
            "device_id": "test-relay#downstream",
            "envelopes": [
                { "sequence": 1, "event": { "type": "device_enrolled", "device_id": "juba-relay" } },
                { "sequence": 2, "event": { "type": "lock_granted", "parcel_id": land.parcel_id, "office_id": "juba-county" } },
            ],
        }));

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn a_county_relay_applies_and_passes_on_the_state_feed(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let mut hub = Hub::new();
    let tablet_key = DeviceKey::generate().unwrap().public_key_base64();
    let values: BTreeMap<String, f64> = [
        ("ministry_approval_feddans", 300.0),
        ("overlap_tolerance_m2", 5.0),
        ("parcel_lock_minutes", 90.0),
        ("dormant_account_days", 60.0),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value))
    .collect();
    let feed = [
        hub.publish(LandEvent::RuleSetPublished(RuleSetPublication {
            version: 2,
            effective_from: "2026-01-01T00:00:00Z".into(),
            gazette_ref: Some("Gazette 14/2026".into()),
            values,
        })),
        hub.publish(LandEvent::DeviceEnrolled(Enrolment {
            device_id: "terekeka-tab-07".into(),
            office_id: "test-county".into(),
            kind: DeviceKind::Tablet,
            public_key: tablet_key,
        })),
        hub.publish(hub_lock(&land.parcel_id, "test-county")),
        hub.publish(LandEvent::DecisionRecorded(DecisionNotice {
            decision_id: laravel::str::uuid().to_string(),
            kind: "rule_set.publish".into(),
            subject_type: "rule_set".into(),
            subject_id: "2".into(),
            outcome: "approved".into(),
            decided_at: "2026-12-01T10:00:00Z".into(),
        })),
    ];
    let http = client::fake().with("ces-hub.test/api/sync/downstream*", hub.feed(&feed));

    let pulled = downstream::pull().await?.unwrap();

    assert_eq!((pulled.applied, pulled.head_sequence, pulled.stopped), (4, 4, None));
    http.assert_sent(|request| {
        request.url().ends_with("after=0") && request.has_header("x-slims-device", "test-relay")
    });
    assert_eq!(app::actions::rule_sets::current().await?.parcel_lock_minutes(), 90);
    assert!(app::actions::devices::find("terekeka-tab-07").await?.is_some());
    assert!(parcel_locks::is_held_by(&land.parcel_id, "test-county").await?);
    app.assert_database_count("upstream_decisions", 1).await;
    assert_eq!(downstream::feed(0).await?.envelopes.len(), 4);

    let again = downstream::pull().await?.unwrap();
    assert_eq!((again.applied, again.duplicates), (0, 4));

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn a_tampered_feed_is_refused(_app: Application) -> laravel::Result<()> {
    let mut hub = Hub::new();
    let mut feed = [hub.publish(hub_lock(&laravel::str::uuid().to_string(), "test-county"))];
    if let LandEvent::LockGranted(lock) = &mut feed[0].event {
        lock.office_id = "forged-county".into();
    }
    let _http = client::fake().with("ces-hub.test/api/sync/downstream*", hub.feed(&feed));

    let pulled = downstream::pull().await?.unwrap();

    assert_eq!(pulled.applied, 0);
    assert_eq!(pulled.stopped, Some(sync_core::ChainError::Tampered { sequence: 1 }));

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn a_county_relay_forwards_its_devices_and_its_own_events(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let envelopes = [tablet.record(&parcel(square(0.0))), tablet.record(&parcel(square(2.0)))];
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(bundle(&envelopes))
        .await
        .assert_ok();
    let http = client::fake()
        .with("ces-hub.test/api/sync/bundles", |request: &client::Request| {
            let bundle: Bundle = request.json().unwrap();
            let head = bundle.envelopes.last().map_or(0, |envelope| envelope.sequence);
            json!({ "accepted": bundle.envelopes.len(), "duplicates": 0, "head_sequence": head,
                    "conflicts": [], "rejected": [], "stopped": null })
        })
        .with(
            "ces-hub.test/api/sync/downstream*",
            json!({ "device_id": "ces-hub#downstream", "envelopes": [] }),
        );

    let round = forwarding::run().await?.unwrap();

    // The relay's own outbox holds the tablet's enrolment, which the state learns from it.
    assert_eq!((round.forwarded.bundles, round.forwarded.accepted), (2, 3));
    http.assert_sent(|request| {
        request.url().ends_with("/api/sync/bundles") && request.header("x-slims-signature").is_some()
    });
    let unforwarded = laravel::db::query!(
        "SELECT (SELECT count(*) FROM sync_inbox WHERE forwarded_at IS NULL)
              + (SELECT count(*) FROM sync_outbox WHERE forwarded_at IS NULL)"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(unforwarded, Some(0));

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn a_gap_upstream_keeps_the_rest_queued(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let envelopes = [tablet.record(&parcel(square(0.0))), tablet.record(&parcel(square(2.0)))];
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(bundle(&envelopes))
        .await
        .assert_ok();
    let _http = client::fake().with(
        "ces-hub.test/api/sync/bundles",
        client::response().status(409).json(json!({
            "accepted": 0, "duplicates": 0, "head_sequence": 0, "conflicts": [], "rejected": [],
            "stopped": { "error": "gap", "expected": 1, "found": 2 },
        })),
    );

    let forwarded = forwarding::forward().await?;

    assert_eq!(forwarded.stopped.len(), 2);
    app.assert_database_count("sync_inbox", 2).await;
    let queued = laravel::db::query!("SELECT count(*) FROM sync_inbox WHERE forwarded_at IS NULL")
        .scalar::<i64>()
        .await?;
    assert_eq!(queued, Some(2));

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn a_county_officer_gets_a_lock_from_the_state_hub(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let registrar = officer("CLA", None).await?;
    let lock_id = laravel::str::uuid().to_string();
    let http = client::fake().with(
        "ces-hub.test/api/parcel-locks",
        client::response().status(201).json(json!({
            "id": lock_id, "parcel_id": land.parcel_id, "office_id": "test-county",
            "case_ref": "REG-7", "expires_at": "2099-01-01T00:00:00Z",
        })),
    );

    app.post("/parcel-locks")
        .acting_as(&registrar)
        .form([("parcel_id", land.parcel_id.as_str()), ("case_ref", "REG-7")])
        .await
        .assert_redirect();

    http.assert_sent(|request| {
        request.data()["case_ref"] == "REG-7" && request.has_header("x-slims-device", "test-relay")
    });
    assert!(parcel_locks::is_held_by(&land.parcel_id, "test-county").await?);
    app.get("/parcel-locks")
        .acting_as(&registrar)
        .await
        .assert_inertia()
        .component("Locks/Index")
        .equals("issuesLocks", false)
        .equals("locks.0.case_ref", "REG-7");

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn without_a_link_no_lock_is_issued(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let registrar = officer("CLA", None).await?;
    let _http = client::fake().with("ces-hub.test/*", client::failed_connection());

    app.post("/parcel-locks")
        .acting_as(&registrar)
        .form([("parcel_id", land.parcel_id.as_str()), ("case_ref", "REG-7")])
        .await
        .assert_invalid(&["parcel_id"]);

    assert!(!parcel_locks::is_held_by(&land.parcel_id, "test-county").await?);

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn a_right_the_state_refuses_is_withdrawn_here(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled_as("tablet-7", "test-county", DeviceKind::Tablet).await?;
    let land = parcel(square(0.0));
    let recorded = tablet.record(&land);
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(tablet.bundle(&[recorded]))
        .await
        .assert_ok();

    let mut hub = Hub::new();
    let lock = hub.publish(hub_lock(&land.parcel_id, "test-county"));
    let _http = client::fake().with(
        "ces-hub.test/api/sync/downstream*",
        hub.feed(std::slice::from_ref(&lock)),
    );
    downstream::pull().await?;

    let grant = tablet.seal(ownership(&land.parcel_id, "party-akol"));
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(tablet.bundle(std::slice::from_ref(&grant)))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [] }));

    let refusal = hub.publish(LandEvent::UpstreamRefused(UpstreamRefusal {
        event_id: grant.event_id.clone(),
        device_id: "tablet-7".into(),
        reason: "the office holds no lock on this parcel".into(),
    }));
    let _http = client::fake().with("ces-hub.test/api/sync/downstream*", hub.feed(&[lock, refusal]));
    downstream::pull().await?;

    app.assert_database_has(
        "rights",
        json!({ "party_ref": "party-akol", "status": "refused_upstream" }),
    )
    .await;
    app.assert_database_has(
        "sync_inbox",
        json!({ "event_id": grant.event_id, "upstream_outcome": "refused" }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn rule_sets_are_published_only_at_the_top_tier(app: Application) -> laravel::Result<()> {
    let commissioner = officer("LC", None).await?;

    app.post("/rule-sets")
        .acting_as(&commissioner)
        .json(json!({
            "effective_from": "2030-01-01T00:00:00Z",
            "gazette_ref": "Gazette 1/2030",
            "values": { "ministry_approval_feddans": 250, "overlap_tolerance_m2": 5,
                        "parcel_lock_minutes": 60, "dormant_account_days": 60 },
        }))
        .await
        .assert_invalid(&["effective_from"]);

    Ok(())
}

#[laravel::test]
async fn a_relay_learns_a_lock_is_released_when_it_is_used(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let juba = Relay::enrolled("juba-relay", OFFICE).await?;
    let mut tablet = Tablet::enrolled().await?;
    signed(
        &app,
        &juba,
        "POST",
        "/api/parcel-locks",
        Some(json!({ "parcel_id": land.parcel_id, "case_ref": "REG-7" })),
    )
    .await
    .assert_status(201);

    let grant = tablet.seal(ownership(&land.parcel_id, "party-akol"));
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(bundle(&[grant]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [] }));

    let types: Vec<String> = downstream::feed(0)
        .await?
        .envelopes
        .iter()
        .map(|envelope| {
            serde_json::to_value(&envelope.event).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        types,
        ["device_enrolled", "device_enrolled", "lock_granted", "lock_released"]
    );

    Ok(())
}
