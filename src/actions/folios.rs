//! Folios (B4.3): one per parcel, listing its rights and encumbrances in priority order of
//! registration (BR-REG-03, s.55, s.57). A folio opens with the first entry registered on its
//! parcel; entries keep their priority after they end, so the folio doubles as the parcel's history.

use ladm_domain::{LandEvent, Restriction, RestrictionKind, RightGrant, RightType, Terms};
use laravel::db;
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::actions::{parcel_locks, parties, sync};
use crate::config::sync::sync as sync_config;
use crate::support::actor::Actor;

/// How many folios one search returns.
pub const PAGE_SIZE: i64 = 50;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Folio {
    pub id: String,
    pub number: String,
    pub parcel_id: String,
    pub parent_folio_id: Option<String>,
    pub parent_number: Option<String>,
    pub status: String,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub land_class: String,
    pub county: String,
    pub payam: String,
    pub area_m2: f64,
}

/// One line of a folio: a right, restriction or encumbrance at its place in the priority order.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Entry {
    pub id: String,
    pub priority: i32,
    pub right_type: String,
    pub is_ownership_class: bool,
    pub party_ref: String,
    pub party_id: Option<String>,
    pub party_name: Option<String>,
    pub status: String,
    pub registered_at: String,
    pub ended_at: Option<String>,
    pub starts_on: Option<String>,
    pub ends_on: Option<String>,
    pub annual_rent: Option<f64>,
    pub parent_right_id: Option<String>,
    pub parent_priority: Option<i32>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Listed {
    pub id: String,
    pub number: String,
    pub parcel_id: String,
    pub status: String,
    pub county: String,
    pub payam: String,
    pub holders: Option<String>,
    pub live_encumbrances: i64,
    pub opened_at: String,
}

/// What an officer asks to enter on a parcel's folio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Right(RightType),
    Restriction(RestrictionKind),
}

impl Kind {
    pub fn parse(value: &str) -> Option<Self> {
        let restriction = match value {
            "caveat" => Some(RestrictionKind::Caveat),
            "mortgage" => Some(RestrictionKind::Mortgage),
            "court_order" => Some(RestrictionKind::CourtOrder),
            _ => None,
        };
        if let Some(kind) = restriction {
            return Some(Self::Restriction(kind));
        }

        let right = match value {
            "customary_ownership" => RightType::CustomaryOwnership,
            "freehold" => RightType::Freehold,
            "lease" => RightType::Lease,
            "sublease" => RightType::Sublease,
            "usufruct" => RightType::Usufruct,
            "easement" => RightType::Easement,
            _ => return None,
        };
        Some(Self::Right(right))
    }

    fn is_ownership_class(self) -> bool {
        matches!(self, Self::Right(right) if right.is_ownership_class())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Registered {
    Registered(String),
    Refused(String),
}

/// Registers a right or encumbrance an officer entered at this tier: sealed as a `LandEvent` and
/// projected onto the folio, under the parcel lock this office holds (BR-REG-02).
pub async fn register(
    actor: &Actor,
    parcel_id: &str,
    party_id: &str,
    kind: Kind,
    terms: Terms,
) -> laravel::Result<Registered> {
    if !parcel_locks::is_held_by(parcel_id, &sync_config().office_id).await? {
        return Ok(Registered::Refused("the office holds no lock on this parcel".into()));
    }
    if let Some(refusal) = party_refusal(party_id, kind.is_ownership_class()).await? {
        return Ok(Registered::Refused(refusal.into()));
    }

    let rrr_id = laravel::str::uuid().to_string();
    let event = match kind {
        Kind::Right(right_type) => LandEvent::RightGranted(RightGrant {
            rrr_id: rrr_id.clone(),
            parcel_id: parcel_id.into(),
            party_ref: party_id.into(),
            right_type,
            terms,
        }),
        Kind::Restriction(kind) => LandEvent::RestrictionRegistered(Restriction {
            rrr_id: rrr_id.clone(),
            parcel_id: parcel_id.into(),
            kind,
            party_ref: party_id.into(),
            terms,
        }),
    };

    db::transaction(async |_| {
        let after = serde_json::to_value(&event)?;
        if let (_, Some(refusal)) = sync::record_locally(event).await? {
            return Ok(Registered::Refused(refusal));
        }
        audit::record(
            actor,
            Change {
                entity_type: "parcel",
                entity_id: parcel_id,
                action: "right_registered",
                before: None,
                after: Some(&after),
                reason: None,
            },
        )
        .await?;

        Ok(Registered::Registered(rrr_id))
    })
    .await
}

/// Why a recorded party may not take this right: a group needs a trustee or member first
/// (BR-PAR-03), and a non-citizen may hold land only by lease (BR-PAR-02).
///
/// References that name no recorded party, as older field captures do, are not checked here.
pub(crate) async fn party_refusal(party_ref: &str, is_ownership_class: bool) -> laravel::Result<Option<&'static str>> {
    let Some(party) = parties::find(party_ref).await? else {
        return Ok(None);
    };

    if party.standing.needs_trustees {
        return Ok(Some("the group needs a trustee or member before it can hold a right"));
    }
    if is_ownership_class && !party.standing.is_citizen {
        return Ok(Some(
            "a non-citizen may hold land only by lease, never freehold or customary ownership",
        ));
    }

    Ok(None)
}

/// The parcel's open folio, opened now if the parcel has none, and locked for this transaction so
/// entries take their priority one at a time. `None` when the parcel's folio has closed, as it does
/// when the parcel is subdivided (B3.8).
pub(crate) async fn open_for(parcel_id: &str) -> laravel::Result<Option<String>> {
    if let Some(found) = latest_for_update(parcel_id).await? {
        return Ok(found);
    }

    db::query!(
        "INSERT INTO folios (number, parcel_id)
         VALUES ('F-' || upper(substr(replace({parcel_id}, '-', ''), 1, 10)), CAST({parcel_id} AS uuid))
         ON CONFLICT (number) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(latest_for_update(parcel_id).await?.flatten())
}

async fn latest_for_update(parcel_id: &str) -> laravel::Result<Option<Option<String>>> {
    let row = db::query!(
        "SELECT id::text AS id, status FROM folios WHERE parcel_id = CAST({parcel_id} AS uuid)
         ORDER BY opened_at DESC LIMIT 1 FOR UPDATE"
    )
    .select_one()
    .await?;

    row.map(|row| {
        let status: String = row.try_get("status")?;
        (status == "open").then(|| row.try_get::<String>("id")).transpose()
    })
    .transpose()
}

/// The priority the next entry on a locked folio takes.
pub(crate) async fn next_priority(folio_id: &str) -> laravel::Result<i32> {
    Ok(
        db::query!(
            "SELECT (coalesce(max(priority), 0) + 1)::int FROM rights WHERE folio_id = CAST({folio_id} AS uuid)"
        )
        .scalar::<i32>()
        .await?
        .unwrap_or(1),
    )
}

pub async fn find(folio_id: &str) -> laravel::Result<Option<Folio>> {
    if laravel::str::Uuid::parse_str(folio_id).is_err() {
        return Ok(None);
    }

    db::query!(
        "SELECT f.id::text AS id, f.number, f.parcel_id::text AS parcel_id,
                f.parent_folio_id::text AS parent_folio_id, parent.number AS parent_number, f.status,
                to_char(f.opened_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS opened_at,
                to_char(f.closed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS closed_at,
                p.land_class, p.county, p.payam, p.area_m2
         FROM folios f
         JOIN parcels p ON p.id = f.parcel_id
         LEFT JOIN folios parent ON parent.id = f.parent_folio_id
         WHERE f.id = CAST({folio_id} AS uuid)"
    )
    .select_one_as()
    .await
}

/// The folio a parcel's register lives on now, if any entry has been registered.
pub async fn for_parcel(parcel_id: &str) -> laravel::Result<Option<String>> {
    if laravel::str::Uuid::parse_str(parcel_id).is_err() {
        return Ok(None);
    }

    db::query!(
        "SELECT id::text FROM folios WHERE parcel_id = CAST({parcel_id} AS uuid) ORDER BY opened_at DESC LIMIT 1"
    )
    .scalar::<String>()
    .await
}

/// Every entry on a folio, live and ended, in priority order.
pub async fn entries(folio_id: &str) -> laravel::Result<Vec<Entry>> {
    db::query!(
        "SELECT r.id::text AS id, r.priority, r.right_type, r.is_ownership_class, r.party_ref,
                p.id::text AS party_id, p.name AS party_name, r.status,
                to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS registered_at,
                to_char(r.ended_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS ended_at,
                to_char(r.starts_on, 'YYYY-MM-DD') AS starts_on, to_char(r.ends_on, 'YYYY-MM-DD') AS ends_on,
                CAST(r.annual_rent AS double precision) AS annual_rent, r.parent_right_id::text AS parent_right_id,
                parent.priority AS parent_priority, r.reason
         FROM rights r
         LEFT JOIN parties p ON p.id::text = r.party_ref
         LEFT JOIN rights parent ON parent.id = r.parent_right_id
         WHERE r.folio_id = CAST({folio_id} AS uuid)
         ORDER BY r.priority"
    )
    .select_as()
    .await
}

/// Folios whose number or parcel ID starts with the term, or with a live holder whose name contains it.
pub async fn search(term: Option<&str>) -> laravel::Result<Vec<Listed>> {
    let term = term.map(str::trim).filter(|term| !term.is_empty());
    let prefix = term.map(|term| format!("{}%", term.to_lowercase().replace(['%', '_'], "")));
    let contains = term.map(|term| format!("%{}%", term.to_lowercase().replace(['%', '_'], "")));

    db::query!(
        "SELECT f.id::text AS id, f.number, f.parcel_id::text AS parcel_id, f.status, p.county, p.payam,
                (SELECT string_agg(coalesce(party.name, r.party_ref), ', ' ORDER BY r.priority)
                 FROM rights r LEFT JOIN parties party ON party.id::text = r.party_ref
                 WHERE r.folio_id = f.id AND r.status = 'live' AND r.is_ownership_class) AS holders,
                (SELECT count(*) FROM rights r
                 WHERE r.folio_id = f.id AND r.status = 'live' AND NOT r.is_ownership_class) AS live_encumbrances,
                to_char(f.opened_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS opened_at
         FROM folios f
         JOIN parcels p ON p.id = f.parcel_id
         WHERE CAST({term} AS text) IS NULL
            OR lower(f.number) LIKE {prefix}
            OR f.parcel_id::text LIKE {prefix}
            OR EXISTS (SELECT 1 FROM rights r JOIN parties party ON party.id::text = r.party_ref
                       WHERE r.folio_id = f.id AND r.status = 'live' AND lower(party.name) LIKE {contains})
         ORDER BY f.opened_at DESC, f.id
         LIMIT {PAGE_SIZE}"
    )
    .select_as()
    .await
}
