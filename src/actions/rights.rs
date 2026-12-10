//! The register of rights, restrictions and responsibilities. Every change here is rights-changing
//! (BR-SYN-02): it needs the office to hold the parcel's lock, and consumes the lock.

use ladm_domain::{Cancellation, Restriction, RightGrant, Terms, Transfer};
use land_rules::terms::{self, Day, EntryKind, Parent, Proposed};
use laravel::db;

use crate::actions::{folios, parcel_locks};

#[derive(Debug, Clone, PartialEq)]
pub enum Changed {
    Done,
    NoParcelLock,
    LiveOwnerExists,
    UnknownRight,
    /// A rule about the parcel or the party refused the entry.
    Refused(String),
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
            return Ok(Changed::Refused(refusal.into()));
        }
        let kind = EntryKind::named(grant.right_type.as_str()).expect("every right type has an entry kind");
        if locks == Locks::Enforce
            && let Some(refusal) = rule_refusal(&grant.parcel_id, kind, &grant.terms).await?
        {
            return Ok(Changed::Refused(refusal));
        }
        insert(
            &grant.rrr_id,
            &grant.parcel_id,
            &grant.party_ref,
            grant.right_type.as_str(),
            grant.right_type.is_ownership_class(),
            &grant.terms,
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
            return Ok(Changed::Refused(refusal.into()));
        }
        if locks == Locks::Enforce && caveated(&transfer.parcel_id).await? {
            return Ok(Changed::Refused(CAVEATED.into()));
        }
        let terms = terms_of(&transfer.rrr_id).await?;
        end(&transfer.rrr_id).await?;

        insert(
            &transfer.new_rrr_id,
            &transfer.parcel_id,
            &transfer.to_party_ref,
            &right_type,
            is_ownership_class,
            &terms,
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
        let Some((right_type, _)) = live_right(&cancellation.rrr_id, &cancellation.parcel_id).await? else {
            return Ok(Changed::UnknownRight);
        };
        if locks == Locks::Enforce && right_type != "caveat" && caveated(&cancellation.parcel_id).await? {
            return Ok(Changed::Refused(CAVEATED.into()));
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
        let entry_kind = EntryKind::named(kind).expect("every restriction has an entry kind");
        if locks == Locks::Enforce
            && let Some(refusal) = rule_refusal(&restriction.parcel_id, entry_kind, &restriction.terms).await?
        {
            return Ok(Changed::Refused(refusal));
        }
        insert(
            &restriction.rrr_id,
            &restriction.parcel_id,
            &restriction.party_ref,
            kind,
            false,
            &restriction.terms,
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
    terms: &Terms,
) -> laravel::Result<Changed> {
    let Some(folio_id) = folios::open_for(parcel_id).await? else {
        return Ok(Changed::Refused("the parcel's folio is closed".into()));
    };
    let priority = folios::next_priority(&folio_id).await?;
    let (starts_on, ends_on, annual_rent, reason) =
        (&terms.starts_on, &terms.ends_on, terms.annual_rent, &terms.reason);
    let parent = terms.parent_rrr_id.as_deref().filter(|id| all_uuids(&[id]));

    db::query!(
        "INSERT INTO rights (id, parcel_id, party_ref, right_type, is_ownership_class, folio_id, priority,
                             starts_on, ends_on, annual_rent, parent_right_id, reason)
         VALUES (CAST({rrr_id} AS uuid), CAST({parcel_id} AS uuid), {party_ref}, {right_type}, {is_ownership_class},
                 CAST({folio_id} AS uuid), {priority}, CAST({starts_on} AS date), CAST({ends_on} AS date),
                 CAST({annual_rent} AS numeric), CAST({parent} AS uuid), {reason})"
    )
    .insert()
    .await?;

    Ok(Changed::Done)
}

const CAVEATED: &str = "a caveat on this parcel blocks the change until it is lifted";

/// Why the entry's terms or a live caveat refuse it (B4.5, BR-REG-06, BR-LSE-01 to 09).
async fn rule_refusal(parcel_id: &str, kind: EntryKind, terms: &Terms) -> laravel::Result<Option<String>> {
    if !terms::passes_caveat(kind) && caveated(parcel_id).await? {
        return Ok(Some(CAVEATED.into()));
    }

    let date = |value: &Option<String>, field: &str| match value {
        None => Ok(None),
        Some(value) => Day::parse(value)
            .map(Some)
            .ok_or(format!("the {field} date is not a real date")),
    };
    let (starts_on, ends_on) = match (date(&terms.starts_on, "start"), date(&terms.ends_on, "end")) {
        (Ok(starts_on), Ok(ends_on)) => (starts_on, ends_on),
        (Err(refusal), _) | (_, Err(refusal)) => return Ok(Some(refusal)),
    };
    let parent = match terms.parent_rrr_id.as_deref() {
        Some(parent_id) => parent_of(parent_id, parcel_id).await?,
        None => None,
    };

    let proposed = Proposed {
        kind,
        starts_on,
        ends_on,
        annual_rent: terms.annual_rent,
        reason: terms.reason.clone(),
        parent,
        today: today().await?,
    };

    Ok(terms::check(&proposed).err().map(|error| error.to_string()))
}

/// The right an entry hangs from, as the term rules see it.
async fn parent_of(parent_id: &str, parcel_id: &str) -> laravel::Result<Option<Parent>> {
    if !all_uuids(&[parent_id]) {
        return Ok(None);
    }
    let row = db::query!(
        "SELECT right_type, status = 'live' AS live, parcel_id = CAST({parcel_id} AS uuid) AS same_parcel,
                to_char(starts_on, 'YYYY-MM-DD') AS starts_on, to_char(ends_on, 'YYYY-MM-DD') AS ends_on
         FROM rights WHERE id = CAST({parent_id} AS uuid)"
    )
    .select_one()
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let (right_type, starts_on, ends_on): (String, Option<String>, Option<String>) = (
        row.try_get("right_type")?,
        row.try_get("starts_on")?,
        row.try_get("ends_on")?,
    );

    Ok(EntryKind::named(&right_type).map(|kind| Parent {
        kind,
        live: row.try_get("live").unwrap_or(false),
        same_parcel: row.try_get("same_parcel").unwrap_or(false),
        starts_on: starts_on.as_deref().and_then(Day::parse),
        ends_on: ends_on.as_deref().and_then(Day::parse),
    }))
}

/// Whether a live caveat that has not expired sits on the parcel's register.
async fn caveated(parcel_id: &str) -> laravel::Result<bool> {
    let today = today().await?.to_string();

    Ok(db::query!(
        "SELECT EXISTS (SELECT 1 FROM rights
                        WHERE parcel_id = CAST({parcel_id} AS uuid) AND right_type = 'caveat' AND status = 'live'
                          AND (ends_on IS NULL OR ends_on > CAST({today} AS date)))"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

/// Today on this tier's clock (BR-GEN-07).
async fn today() -> laravel::Result<Day> {
    let now = laravel::now().timestamp();
    let today = db::query!("SELECT to_char(CAST({now} AS timestamptz) AT TIME ZONE 'UTC', 'YYYY-MM-DD')")
        .scalar::<String>()
        .await?
        .expect("today");

    Ok(Day::parse(&today).expect("the database gives real dates"))
}

/// A right's terms, carried to its successor on transfer.
async fn terms_of(rrr_id: &str) -> laravel::Result<Terms> {
    let row = db::query!(
        "SELECT to_char(starts_on, 'YYYY-MM-DD') AS starts_on, to_char(ends_on, 'YYYY-MM-DD') AS ends_on,
                CAST(annual_rent AS double precision) AS annual_rent, parent_right_id::text AS parent_rrr_id, reason
         FROM rights WHERE id = CAST({rrr_id} AS uuid)"
    )
    .select_one()
    .await?;

    row.map(|row| {
        Ok(Terms {
            starts_on: row.try_get("starts_on")?,
            ends_on: row.try_get("ends_on")?,
            annual_rent: row.try_get("annual_rent")?,
            parent_rrr_id: row.try_get("parent_rrr_id")?,
            reason: row.try_get("reason")?,
        })
    })
    .transpose()
    .map(Option::unwrap_or_default)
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
