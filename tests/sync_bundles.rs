mod support;

use app::actions::parcel_locks;
use app::support::actor::Actor;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use support::{OFFICE, Tablet, bundle, ownership, parcel, square};

#[laravel::test]
async fn an_unenrolled_device_is_refused(app: Application) {
    let mut tablet = Tablet::unenrolled();
    let envelope = tablet.record(&parcel(square(0.0)));

    post_bundle(&app, bundle(&[envelope])).await.assert_forbidden();
}

#[laravel::test]
async fn an_enrolled_devices_parcels_are_applied(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let (first, second) = (parcel(square(0.0)), parcel(square(2.0)));
    let envelopes = [tablet.record(&first), tablet.record(&second)];

    post_bundle(&app, bundle(&envelopes))
        .await
        .assert_ok()
        .assert_json(json!({ "accepted": 2, "duplicates": 0, "head_sequence": 2 }));

    app.assert_database_has(
        "parcels",
        json!({ "id": second.parcel_id, "origin_device_id": "tablet-7" }),
    )
    .await;
    app.assert_database_count("sync_inbox", 2).await;

    Ok(())
}

#[laravel::test]
async fn a_resent_bundle_is_not_applied_twice(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let envelopes = [tablet.record(&parcel(square(0.0)))];
    post_bundle(&app, bundle(&envelopes)).await.assert_ok();

    post_bundle(&app, bundle(&envelopes))
        .await
        .assert_ok()
        .assert_json(json!({ "accepted": 0, "duplicates": 1, "head_sequence": 1 }));

    app.assert_database_count("parcels", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_gap_in_the_chain_asks_the_device_to_resend(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let first = tablet.record(&parcel(square(0.0)));
    let _lost = tablet.record(&parcel(square(2.0)));
    let third = tablet.record(&parcel(square(4.0)));

    post_bundle(&app, bundle(&[first, third]))
        .await
        .assert_status(409)
        .assert_json(json!({
            "accepted": 1,
            "head_sequence": 1,
            "stopped": { "error": "gap", "expected": 2, "found": 3 },
        }));

    Ok(())
}

#[laravel::test]
async fn a_tampered_envelope_is_refused(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let mut envelope = tablet.record(&parcel(square(0.0)));
    if let ladm_domain::LandEvent::ParcelRecorded(parcel) = &mut envelope.event {
        parcel.boundary_wkt = square(9.0);
    }

    post_bundle(&app, bundle(&[envelope]))
        .await
        .assert_status(409)
        .assert_json(json!({ "accepted": 0, "stopped": { "error": "tampered", "sequence": 1 } }));

    app.assert_database_count("parcels", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_overlapping_parcel_from_the_field_opens_a_conflict(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let envelopes = [tablet.record(&parcel(square(0.0))), tablet.record(&parcel(square(0.5)))];

    post_bundle(&app, bundle(&envelopes))
        .await
        .assert_ok()
        .assert_json(json!({ "accepted": 2, "conflicts": [{ "sequence": 2 }] }));

    app.assert_database_has("sync_inbox", json!({ "sequence": 2, "outcome": "conflict" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_right_needs_the_offices_parcel_lock(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let land = parcel(square(0.0));
    let recorded = tablet.record(&land);
    let grant = tablet.seal(ownership(&land.parcel_id, "party-akol"));

    post_bundle(&app, bundle(&[recorded, grant]))
        .await
        .assert_ok()
        .assert_json(json!({
            "accepted": 2,
            "rejected": [{ "sequence": 2, "reason": "the office holds no lock on this parcel" }],
        }));

    app.assert_database_count("rights", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_locked_parcel_takes_one_owner_and_the_lock_is_consumed(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let land = parcel(square(0.0));
    post_bundle(&app, bundle(&[tablet.record(&land)])).await.assert_ok();
    parcel_locks::acquire(&Actor::system(), &land.parcel_id, OFFICE, "ALLOC-1").await?;

    let grant = tablet.seal(ownership(&land.parcel_id, "party-akol"));
    post_bundle(&app, bundle(&[grant]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [] }));
    assert!(!parcel_locks::is_held_by(&land.parcel_id, OFFICE).await?);

    parcel_locks::acquire(&Actor::system(), &land.parcel_id, OFFICE, "ALLOC-2").await?;
    let double = tablet.seal(ownership(&land.parcel_id, "party-deng"));
    post_bundle(&app, bundle(&[double]))
        .await
        .assert_ok()
        .assert_json(json!({ "rejected": [{ "reason": "the parcel already has a live owner" }] }));

    app.assert_database_count("rights", 1).await;

    Ok(())
}

/// Over a bad link, chunks arrive cut short, reversed, with holes or not at all. The tablet resends
/// from the head the relay reports, and the relay must end up holding every event exactly once.
#[laravel::test]
async fn delivery_over_a_bad_link_converges(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let envelopes: Vec<_> = (0..30)
        .map(|n| tablet.record(&parcel(square(n as f64 * 2.0))))
        .collect();
    let mut head = 0usize;
    let mut seed = 11u64;

    for _ in 0..200 {
        if head == envelopes.len() {
            break;
        }

        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let roll = (seed >> 33) as usize;
        let mut chunk = envelopes[head..(head + 6).min(envelopes.len())].to_vec();

        match roll % 5 {
            0 => continue,
            1 => chunk.truncate(roll % chunk.len()),
            2 => chunk.reverse(),
            3 => {
                chunk.remove(roll % chunk.len());
            }
            _ => {}
        }
        if roll.is_multiple_of(3) && head > 0 {
            chunk.push(envelopes[head - 1].clone());
        }

        let receipt = post_bundle(&app, bundle(&chunk)).await.json();
        head = receipt["head_sequence"].as_u64().unwrap() as usize;
    }

    assert_eq!(head, envelopes.len());
    app.assert_database_count("parcels", 30).await;
    app.assert_database_count("sync_inbox", 30).await;

    Ok(())
}

async fn post_bundle(app: &Application, body: String) -> TestResponse {
    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(body)
        .await
}
