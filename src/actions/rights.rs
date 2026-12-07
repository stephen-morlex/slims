//! The register of rights, restrictions and responsibilities. Every change here is rights-changing
//! (BR-SYN-02): it needs the office to hold the parcel's lock, and consumes the lock.

use ladm_domain::{Cancellation, Restriction, RightGrant, Transfer};
use laravel::db;

use crate::actions::{folios, parcel_locks};

#[derive(Debug, Clone, PartialEq)]
pub enum Changed {
    Done,
    NoParcelLock,
    LiveOwnerExists,
    UnknownRight,
    /// A rule about the parcel or the party refused the entry.
    Refused(&'static str),
}

/// Whether to check the parcel lock: always, except when replaying the outcome the tier above
/// already recorded (B2.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locks {
    Enforce,
    Trusted,
}

/// Registers a right on a parcel.
pub async fn grant(grant: &RightGrant, office_id: &str, locks: Locks) -> laravel::Result<Changed> {
    if !all_uuids(&[&grant.rrr_id, &grant.parcel_id]) {
        return Ok(Changed::NoParcelLock);
    }

    under_lock(&grant.parcel_id, office_id, locks, async || {
        if let Some(refusal) = folios::party_refusal(&grant.party_ref, grant.right_type.is_ownership_class()).await? {
            return Ok(Changed::Refused(refusal));
        }
        insert(
            &grant.rrr_id,
            &grant.parcel_id,
            &grant.party_ref,
            grant.right_type.as_str(),
            grant.right_type.is_ownership_class(),
        )
        .await
    })
    .await
}

/// Ends a right and registers its successor for the new party, keeping the right type.
pub async fn transfer(transfer: &Transfer, office_id: &str, locks: Locks) -> laravel::Result<Changed> {
    if !all_uuids(&[&transfer.rrr_id, &transfer.new_rrr_id, &transfer.parcel_id]) {
        return Ok(Changed::UnknownRight);
    }

    under_lock(&transfer.parcel_id, office_id, locks, async || {
        let Some((right_type, is_ownership_class)) = live_right(&transfer.rrr_id, &transfer.parcel_id).await? else {
            return Ok(Changed::UnknownRight);
        };
        if let Some(refusal) = folios::party_refusal(&transfer.to_party_ref, is_ownership_class).await? {
            return Ok(Changed::Refused(refusal));
        }
        end(&transfer.rrr_id).await?;

        insert(
            &transfer.new_rrr_id,
            &transfer.parcel_id,
            &transfer.to_party_ref,
            &right_type,
            is_ownership_class,
        )
        .await
    })
    .await
}

/// Ends a right.
pub async fn cancel(cancellation: &Cancellation, office_id: &str, locks: Locks) -> laravel::Result<Changed> {
    if !all_uuids(&[&cancellation.rrr_id, &cancellation.parcel_id]) {
        return Ok(Changed::UnknownRight);
    }

    under_lock(&cancellation.parcel_id, office_id, locks, async || {
        if live_right(&cancellation.rrr_id, &cancellation.parcel_id)
            .await?
            .is_none()
        {
            return Ok(Changed::UnknownRight);
        }
        end(&cancellation.rrr_id).await?;

        Ok(Changed::Done)
    })
    .await
}

/// Registers a caveat, mortgage or court order on a parcel.
pub async fn restrict(restriction: &Restriction, office_id: &str, locks: Locks) -> laravel::Result<Changed> {
    if !all_uuids(&[&restriction.rrr_id, &restriction.parcel_id]) {
        return Ok(Changed::NoParcelLock);
    }
    let kind = match restriction.kind {
        ladm_domain::RestrictionKind::Caveat => "caveat",
        ladm_domain::RestrictionKind::Mortgage => "mortgage",
        ladm_domain::RestrictionKind::CourtOrder => "court_order",
    };

    under_lock(&restriction.parcel_id, office_id, locks, async || {
        insert(
            &restriction.rrr_id,
            &restriction.parcel_id,
            &restriction.party_ref,
            kind,
            false,
        )
        .await
    })
    .await
}

/// Checks and consumes the lock for a rights-changing decision whose record lives in another module,
/// such as an allocation approval.
pub async fn consume_lock(parcel_id: &str, office_id: &str, locks: Locks) -> laravel::Result<Changed> {
    if !all_uuids(&[parcel_id]) {
        return Ok(Changed::NoParcelLock);
    }

    under_lock(parcel_id, office_id, locks, async || Ok(Changed::Done)).await
}

async fn under_lock(
    parcel_id: &str,
    office_id: &str,
    locks: Locks,
    change: impl AsyncFnOnce() -> laravel::Result<Changed>,
) -> laravel::Result<Changed> {
    if locks == Locks::Enforce && !parcel_locks::is_held_by(parcel_id, office_id).await? {
        return Ok(Changed::NoParcelLock);
    }

    let changed = db::transaction(async |_| change().await).await;

    match changed {
        Ok(Changed::Done) => {
            if locks == Locks::Enforce {
                parcel_locks::release_for(parcel_id, office_id).await?;
            }
            Ok(Changed::Done)
        }
        Ok(other) => Ok(other),
        Err(error) if db::is_unique_violation(&error) => Ok(Changed::LiveOwnerExists),
        Err(error) => Err(error),
    }
}

async fn insert(
    rrr_id: &str,
    parcel_id: &str,
    party_ref: &str,
    right_type: &str,
    is_ownership_class: bool,
) -> laravel::Result<Changed> {
    let Some(folio_id) = folios::open_for(parcel_id).await? else {
        return Ok(Changed::Refused("the parcel's folio is closed"));
    };
    let priority = folios::next_priority(&folio_id).await?;

    db::query!(
        "INSERT INTO rights (id, parcel_id, party_ref, right_type, is_ownership_class, folio_id, priority)
         VALUES (CAST({rrr_id} AS uuid), CAST({parcel_id} AS uuid), {party_ref}, {right_type}, {is_ownership_class},
                 CAST({folio_id} AS uuid), {priority})"
    )
    .insert()
    .await?;

    Ok(Changed::Done)
}

async fn live_right(rrr_id: &str, parcel_id: &str) -> laravel::Result<Option<(String, bool)>> {
    let row = db::query!(
        "SELECT right_type, is_ownership_class FROM rights
         WHERE id = CAST({rrr_id} AS uuid) AND parcel_id = CAST({parcel_id} AS uuid) AND status = 'live'"
    )
    .select_one()
    .await?;

    row.map(|row| Ok((row.try_get("right_type")?, row.try_get("is_ownership_class")?)))
        .transpose()
}

async fn end(rrr_id: &str) -> laravel::Result<()> {
    db::query!("UPDATE rights SET status = 'ended', ended_at = now() WHERE id = CAST({rrr_id} AS uuid)")
        .update()
        .await?;

    Ok(())
}

fn all_uuids(ids: &[&str]) -> bool {
    ids.iter().all(|id| laravel::str::Uuid::parse_str(id).is_ok())
}
