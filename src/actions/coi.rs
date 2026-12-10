//! Conflict-of-interest declarations (BR-GEN-04, US-CLA-04): a declared officer can no longer
//! propose or decide anything on the case.

use laravel::db;

use crate::actions::audit::{self, Change};
use crate::models::User;
use crate::support::actor::Actor;

pub async fn declare(
    officer: &User,
    actor: &Actor,
    case_ref: &str,
    party_ref: Option<&str>,
    reason: &str,
) -> laravel::Result<()> {
    db::transaction(async |_| {
        let (user_id, now) = (officer.id as i64, laravel::now().timestamp());

        let inserted = db::query!(
            "INSERT INTO coi_declarations (user_id, case_ref, party_ref, reason, declared_at)
             VALUES ({user_id}, {case_ref}, {party_ref}, {reason}, {now})
             ON CONFLICT (user_id, case_ref) DO NOTHING"
        )
        .insert()
        .await?;

        if inserted.rows_affected() == 0 {
            return Ok(());
        }

        // The declarer cannot go on holding the case, so it returns to the other officers' queues (BR-WQ-04).
        let released = db::query!(
            "UPDATE cases SET assignee_id = NULL
             WHERE number = {case_ref} AND assignee_id = {user_id} AND status = 'open' RETURNING id"
        )
        .update_returning()
        .await?
        .is_some();
        if released {
            db::query!(
                "UPDATE case_steps SET assignee_id = NULL
                 WHERE case_id = (SELECT id FROM cases WHERE number = {case_ref}) AND completed_at IS NULL"
            )
            .update()
            .await?;
        }

        let after = serde_json::json!({ "officer": officer.id, "party": party_ref, "released": released });
        audit::record(
            actor,
            Change {
                entity_type: "case",
                entity_id: case_ref,
                action: "conflict_declared",
                before: None,
                after: Some(&after),
                reason: Some(reason),
            },
        )
        .await
    })
    .await
}

pub async fn is_conflicted(user_id: u64, case_ref: &str) -> laravel::Result<bool> {
    let user_id = user_id as i64;

    let declared = db::query!(
        "SELECT EXISTS (SELECT 1 FROM coi_declarations WHERE user_id = {user_id} AND case_ref = {case_ref})"
    )
    .scalar::<bool>()
    .await?;

    Ok(declared.unwrap_or(false))
}
