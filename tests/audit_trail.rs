mod support;

use app::actions::audit::{self, Change};
use app::support::actor::Actor;
use laravel::testing::prelude::*;
use support::officer;

#[laravel::test]
async fn auditors_read_a_records_full_history(app: Application) -> laravel::Result<()> {
    let auditor = officer("AUD", None).await?;
    let change = json!({ "status": "recorded" });
    audit::record(
        &Actor::device("tablet-7", "terekeka-county"),
        Change {
            entity_type: "parcel",
            entity_id: "p-1",
            action: "received",
            before: None,
            after: Some(&change),
            reason: Some("field capture"),
        },
    )
    .await?;

    app.get("/audit/parcel/p-1")
        .acting_as(&auditor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Audit/Trail")
        .equals("entries.0.device_id", "tablet-7")
        .equals("entries.0.office_id", "terekeka-county")
        .equals("entries.0.reason", "field capture");

    Ok(())
}

#[laravel::test]
async fn only_auditors_read_the_trail(app: Application) -> laravel::Result<()> {
    let clerk = officer("CLA", None).await?;

    app.get("/audit/parcel/p-1").acting_as(&clerk).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn every_write_request_is_audited(app: Application) -> laravel::Result<()> {
    let clerk = officer("CLA", None).await?;

    app.post("/cases/ALLOC-9/conflict-declarations")
        .acting_as(&clerk)
        .form([("reason", "I own the neighbouring plot")])
        .await;

    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "http_request", "entity_id": "/cases/ALLOC-9/conflict-declarations", "action": "POST" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_chain_verifies_and_the_log_cannot_be_edited(_app: Application) -> laravel::Result<()> {
    for n in 0..3 {
        let after = json!({ "n": n });
        audit::record(
            &Actor::system(),
            Change {
                entity_type: "parcel",
                entity_id: "p-2",
                action: "touched",
                before: None,
                after: Some(&after),
                reason: None,
            },
        )
        .await?;
    }

    let check = audit::verify_chain().await?;
    assert_eq!(check.broken_at, None);
    assert!(check.checked >= 3);

    let edit = laravel::db::transaction(async |tx| {
        laravel::db::query!(tx, "UPDATE audit_events SET reason = 'forged'")
            .update()
            .await
    })
    .await;
    assert!(edit.is_err(), "the audit log must reject updates");

    Ok(())
}
