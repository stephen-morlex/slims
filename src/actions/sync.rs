use ladm_domain::{LandEvent, UpstreamRefusal};
use laravel::db;
use serde::{Deserialize, Serialize};
use sync_core::{Bundle, ChainError, ChainHead, Envelope, Outbox};

use crate::actions::audit::{self, Change};
use crate::actions::devices::{self, Device};
use crate::actions::downstream;
use crate::actions::parcels::{self, Recorded, Upgraded};
use crate::actions::parties;
use crate::actions::rights::{self, Changed, Locks};
use crate::config::sync::sync;
use crate::support::actor::Actor;

/// The most envelopes one forwarded bundle carries.
pub const BUNDLE_LIMIT: i64 = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Receipt {
    pub accepted: usize,
    pub duplicates: usize,
    pub head_sequence: u64,
    pub conflicts: Vec<Refusal>,
    pub rejected: Vec<Refusal>,
    pub stopped: Option<ChainError>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Refusal {
    pub event_id: String,
    pub sequence: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Received {
    Receipt(Receipt),
    UnknownDevice,
}

/// What became of an event at this tier.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Applied,
    Conflict(String),
    Rejected(String),
}

impl Outcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Conflict(_) => "conflict",
            Self::Rejected(_) => "rejected",
        }
    }

    fn reason(&self) -> Option<&str> {
        match self {
            Self::Applied => None,
            Self::Conflict(reason) | Self::Rejected(reason) => Some(reason),
        }
    }
}

/// Who sealed the event being applied, which decides what it may do.
enum Source<'a> {
    /// An enrolled tablet or a lower tier's relay.
    Device(&'a Device),
    /// This tier itself.
    Local,
    /// The replay log of the tier above, whose outcome is taken as recorded (B2.11).
    Replay,
}

/// Accepts a bundle from an enrolled device: every intact envelope that extends the device's chain
/// is applied and stored, and the receipt tells the sender where to resume.
pub async fn receive(bundle: &Bundle) -> laravel::Result<Received> {
    let Some(device) = devices::find(&bundle.device_id).await? else {
        return Ok(Received::UnknownDevice);
    };

    db::transaction(async |_| {
        let device_id = &device.id;
        db::query!("SELECT 1 FROM devices WHERE id = {device_id} FOR UPDATE")
            .select()
            .await?;

        let keyring = devices::keyring(&device).await?;
        let head = inbox_head(&bundle.device_id).await?;
        let verified = sync_core::verify(bundle, &keyring, &head);

        let mut receipt = Receipt {
            accepted: 0,
            duplicates: verified.duplicates,
            head_sequence: verified.head.sequence,
            conflicts: Vec::new(),
            rejected: Vec::new(),
            stopped: verified.stopped,
        };

        for envelope in &verified.fresh {
            let outcome = apply(envelope, Source::Device(&device)).await?;
            store_in_inbox(envelope, &outcome, None).await?;
            audit_envelope(envelope, &outcome).await?;

            match outcome {
                Outcome::Applied => {}
                Outcome::Conflict(reason) => receipt.conflicts.push(refusal(envelope, reason)),
                Outcome::Rejected(reason) => {
                    downstream::publish(LandEvent::UpstreamRefused(UpstreamRefusal {
                        event_id: envelope.event_id.clone(),
                        device_id: envelope.device_id.clone(),
                        reason: reason.clone(),
                    }))
                    .await?;
                    receipt.rejected.push(refusal(envelope, reason));
                }
            }
            receipt.accepted += 1;
        }

        Ok(Received::Receipt(receipt))
    })
    .await
}

/// Records an event made at this tier and seals it into the outbox for forwarding upstream.
pub async fn record_locally(event: LandEvent) -> laravel::Result<(Envelope, Option<String>)> {
    let sync = sync();
    let key = sync.key()?;

    db::transaction(async |_| {
        db::query!("SELECT pg_advisory_xact_lock(hashtext('sync_outbox'))")
            .statement()
            .await?;

        let head = outbox_head().await?;
        let mut outbox = Outbox::new(&sync.device_id, &sync.office_id, key, head);
        let envelope = outbox.seal(event, laravel::now().timestamp().to_string());

        let refused = apply(&envelope, Source::Local).await?.reason().map(String::from);
        store_in_outbox(&envelope, false).await?;

        Ok((envelope, refused))
    })
    .await
}

/// Restores one envelope from the tier above's replay log with the outcome recorded there; it
/// must still extend its device's chain under the device's keys.
pub async fn restore(envelope: &Envelope, outcome: &str, reason: Option<&str>) -> laravel::Result<Restored> {
    let own = sync().device_id;

    db::transaction(async |_| {
        let (head, keyring) = if envelope.device_id == own {
            (
                outbox_head().await?,
                sync_core::Keyring::single(sync().key()?.public_key_base64()),
            )
        } else {
            let Some(device) = devices::find(&envelope.device_id).await? else {
                return Ok(Restored::UnknownDevice);
            };
            (inbox_head(&envelope.device_id).await?, devices::keyring(&device).await?)
        };

        let bundle = Bundle {
            device_id: envelope.device_id.clone(),
            envelopes: vec![envelope.clone()],
        };
        let verified = sync_core::verify(&bundle, &keyring, &head);
        if let Some(error) = verified.stopped {
            return Ok(Restored::Broken(error));
        }
        if verified.fresh.is_empty() {
            return Ok(Restored::AlreadyHeld);
        }

        let recorded = match (outcome, reason) {
            ("applied", _) => Outcome::Applied,
            ("conflict", reason) => Outcome::Conflict(reason.unwrap_or_default().to_string()),
            (_, reason) => Outcome::Rejected(reason.unwrap_or_default().to_string()),
        };
        // A refused event is kept in the log but never applied.
        if matches!(recorded, Outcome::Applied | Outcome::Conflict(_)) {
            apply(envelope, Source::Replay).await?;
        }

        if envelope.device_id == own {
            store_in_outbox(envelope, true).await?;
        } else {
            store_in_inbox(envelope, &recorded, Some(laravel::now().timestamp())).await?;
        }

        Ok(Restored::Restored)
    })
    .await
}

#[derive(Debug, Clone, PartialEq)]
pub enum Restored {
    Restored,
    AlreadyHeld,
    UnknownDevice,
    Broken(ChainError),
}

/// Everything this tier has not yet forwarded upstream: its own outbox, then each device's
/// unforwarded inbox envelopes, one bundle per chain.
pub async fn pending_bundles() -> laravel::Result<Vec<Bundle>> {
    let mut bundles = Vec::new();

    let own = pending_bundle().await?;
    if !own.envelopes.is_empty() {
        bundles.push(own);
    }

    let devices = db::query!("SELECT DISTINCT device_id FROM sync_inbox WHERE forwarded_at IS NULL ORDER BY device_id")
        .select_as::<String>()
        .await?;

    for device_id in devices {
        let rows = db::query!(
            "SELECT envelope::text FROM sync_inbox WHERE device_id = {device_id} AND forwarded_at IS NULL
             ORDER BY sequence LIMIT {BUNDLE_LIMIT}"
        )
        .select_as::<String>()
        .await?;

        bundles.push(Bundle {
            device_id,
            envelopes: parse(&rows)?,
        });
    }

    Ok(bundles)
}

/// The outbox events not yet forwarded upstream, as one bundle for the network or a USB courier.
pub async fn pending_bundle() -> laravel::Result<Bundle> {
    let rows = db::query!(
        "SELECT envelope::text FROM sync_outbox WHERE forwarded_at IS NULL ORDER BY sequence LIMIT {BUNDLE_LIMIT}"
    )
    .select_as::<String>()
    .await?;

    Ok(Bundle {
        device_id: sync().device_id,
        envelopes: parse(&rows)?,
    })
}

/// Marks this tier's outbox events as forwarded once the upstream tier's receipt reports its head.
pub async fn mark_forwarded(up_to_sequence: u64) -> laravel::Result<u64> {
    mark_chain_forwarded(&sync().device_id, up_to_sequence).await
}

/// Marks a chain's events as forwarded up to the head the tier above reports holding.
pub async fn mark_chain_forwarded(device_id: &str, up_to_sequence: u64) -> laravel::Result<u64> {
    let (now, up_to) = (laravel::now().timestamp(), up_to_sequence as i64);

    if device_id == sync().device_id {
        return db::query!(
            "UPDATE sync_outbox SET forwarded_at = {now} WHERE forwarded_at IS NULL AND sequence <= {up_to}"
        )
        .update()
        .await;
    }

    db::query!(
        "UPDATE sync_inbox SET forwarded_at = {now}
         WHERE device_id = {device_id} AND forwarded_at IS NULL AND sequence <= {up_to}"
    )
    .update()
    .await
}

/// The head this tier holds for every chain it has received, for a courier receipt.
pub async fn inbox_heads() -> laravel::Result<Vec<(String, u64)>> {
    let rows =
        db::query!("SELECT device_id, max(sequence) AS sequence FROM sync_inbox GROUP BY device_id ORDER BY device_id")
            .select()
            .await?;

    rows.iter()
        .map(|row| {
            Ok((
                row.try_get::<String>("device_id")?,
                row.try_get::<i64>("sequence")? as u64,
            ))
        })
        .collect()
}

/// A page of this tier's inbox, in arrival order, for the given office's relay to replay.
pub async fn log(office_id: &str, after_position: i64) -> laravel::Result<Vec<LogEntry>> {
    db::query!(
        "SELECT position, outcome, reason, envelope::text AS envelope FROM sync_inbox
         WHERE position > {after_position} AND envelope->>'office_id' = {office_id}
         ORDER BY position LIMIT {BUNDLE_LIMIT}"
    )
    .select_as()
    .await
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, db::FromRow)]
pub struct LogEntry {
    pub position: i64,
    pub outcome: String,
    pub reason: Option<String>,
    pub envelope: String,
}

async fn apply(envelope: &Envelope, source: Source<'_>) -> laravel::Result<Outcome> {
    let event = &envelope.event;
    let office_id = &envelope.office_id;

    if let Source::Device(device) = source {
        if event.is_downstream_only() {
            return Ok(Outcome::Rejected(
                "only a higher tier issues locks, rule sets and decisions".into(),
            ));
        }
        if let Some(refusal) = trust_refusal(device, event).await? {
            return Ok(Outcome::Rejected(refusal.into()));
        }
    }

    let locks = match source {
        Source::Replay => Locks::Trusted,
        _ => Locks::Enforce,
    };

    let outcome = match event {
        LandEvent::ParcelRecorded(parcel) => match parcels::record(parcel, Some(&envelope.device_id)).await? {
            Recorded::Clear => Outcome::Applied,
            Recorded::InConflict(overlaps) => Outcome::Conflict(format!(
                "overlaps {} live parcel(s); a conflict case is open for the county surveyor",
                overlaps.len()
            )),
            Recorded::Escalated(layers) => Outcome::Conflict(format!(
                "takes in {} protected layer(s); a case is open for the Payam Land Council",
                layers.len()
            )),
            Recorded::Rejected(reason) => Outcome::Rejected(reason.into()),
        },
        LandEvent::SurveyRecorded(survey) => {
            match parcels::upgrade_geometry(survey, Some(&envelope.device_id)).await? {
                Upgraded::Upgraded { conflicts, .. } if !conflicts.is_empty() => Outcome::Conflict(format!(
                    "the new boundary overlaps {} live parcel(s); a conflict case is open for the county surveyor",
                    conflicts.len()
                )),
                Upgraded::Upgraded { .. } | Upgraded::AlreadyApplied => Outcome::Applied,
                Upgraded::Rejected(reason) => Outcome::Rejected(reason.into()),
            }
        }
        LandEvent::RightGranted(grant) => changed(rights::grant(grant, office_id, locks).await?),
        LandEvent::RightTransferred(transfer) => changed(rights::transfer(transfer, office_id, locks).await?),
        LandEvent::RightCancelled(cancellation) => changed(rights::cancel(cancellation, office_id, locks).await?),
        LandEvent::RestrictionRegistered(restriction) => {
            changed(rights::restrict(restriction, office_id, locks).await?)
        }
        LandEvent::AllocationApproved(allocation) => {
            changed(rights::consume_lock(&allocation.parcel_id, office_id, locks).await?)
        }
        LandEvent::DeviceEnrolled(enrolment) => {
            let actor = Actor::device(&envelope.device_id, office_id);
            match devices::apply_enrolment(&actor, enrolment).await? {
                devices::Enrolled::Refused(reason) if !matches!(source, Source::Local) => {
                    Outcome::Rejected(reason.into())
                }
                _ => {
                    if !matches!(source, Source::Local) {
                        downstream::publish(event.clone()).await?;
                    }
                    Outcome::Applied
                }
            }
        }
        LandEvent::DeviceRevoked(revocation) => {
            let actor = Actor::device(&envelope.device_id, office_id);
            if matches!(
                devices::apply_revocation(&actor, revocation).await?,
                devices::Revoked::Revoked { .. }
            ) && !matches!(source, Source::Local)
            {
                downstream::publish(event.clone()).await?;
            }
            Outcome::Applied
        }
        LandEvent::KeyRotated(rotation) => {
            if !matches!(source, Source::Local) {
                devices::add_key(
                    &envelope.device_id,
                    office_id,
                    envelope.sequence + 1,
                    &rotation.public_key,
                )
                .await?;
            }
            Outcome::Applied
        }
        LandEvent::PartyRecorded(party) => refused(parties::apply_party(party, &envelope.device_id, office_id).await?),
        LandEvent::PartyMemberAdded(membership) => refused(parties::apply_membership(membership, office_id).await?),
        LandEvent::IdentityEvidenceRecorded(evidence) => refused(parties::apply_evidence(evidence, office_id).await?),
        // Applications, consultations, inspections, permits, disputes and document links
        // are low-risk (BR-SYN-01): accepted offline into the event log, which their modules project.
        _ => Outcome::Applied,
    };

    Ok(outcome)
}

/// Only a relay may change trust, and only for devices of its own office.
async fn trust_refusal(device: &Device, event: &LandEvent) -> laravel::Result<Option<&'static str>> {
    let device_id = match event {
        LandEvent::DeviceEnrolled(enrolment) => {
            if enrolment.office_id != device.office_id {
                return Ok(Some("a relay enrols devices only for its own office"));
            }
            &enrolment.device_id
        }
        LandEvent::DeviceRevoked(revocation) => &revocation.device_id,
        _ => return Ok(None),
    };

    if !device.is_relay() {
        return Ok(Some("only a relay may enrol or revoke devices"));
    }

    let target = devices::find(device_id).await?;
    if target.is_some_and(|target| target.office_id != device.office_id) {
        return Ok(Some("a relay changes trust only for devices of its own office"));
    }

    Ok(None)
}

fn refused(refusal: Option<String>) -> Outcome {
    refusal.map_or(Outcome::Applied, Outcome::Rejected)
}

fn changed(changed: Changed) -> Outcome {
    match changed {
        Changed::Done => Outcome::Applied,
        Changed::NoParcelLock => Outcome::Rejected("the office holds no lock on this parcel".into()),
        Changed::LiveOwnerExists => Outcome::Rejected("the parcel already has a live owner".into()),
        Changed::UnknownRight => Outcome::Rejected("there is no live right with this ID on the parcel".into()),
        Changed::Refused(reason) => Outcome::Rejected(reason.into()),
    }
}

async fn store_in_inbox(
    envelope: &Envelope,
    outcome: &Outcome,
    forwarded_at: Option<laravel::time::Timestamp>,
) -> laravel::Result<()> {
    let (outcome, reason) = (outcome.as_str(), outcome.reason());
    let (event_id, device_id, hash) = (&envelope.event_id, &envelope.device_id, &envelope.hash);
    let sequence = envelope.sequence as i64;
    let json = serde_json::to_string(envelope)?;

    db::query!(
        "INSERT INTO sync_inbox (event_id, device_id, sequence, hash, envelope, outcome, reason, forwarded_at)
         VALUES (CAST({event_id} AS uuid), {device_id}, {sequence}, {hash}, CAST({json} AS jsonb), {outcome}, {reason},
                 {forwarded_at})"
    )
    .insert()
    .await?;

    Ok(())
}

async fn store_in_outbox(envelope: &Envelope, forwarded: bool) -> laravel::Result<()> {
    let (sequence, event_id, hash) = (envelope.sequence as i64, &envelope.event_id, &envelope.hash);
    let json = serde_json::to_string(envelope)?;
    let forwarded_at = forwarded.then(|| laravel::now().timestamp());

    db::query!(
        "INSERT INTO sync_outbox (sequence, event_id, hash, envelope, forwarded_at)
         VALUES ({sequence}, CAST({event_id} AS uuid), {hash}, CAST({json} AS jsonb), {forwarded_at})"
    )
    .insert()
    .await?;

    Ok(())
}

async fn audit_envelope(envelope: &Envelope, outcome: &Outcome) -> laravel::Result<()> {
    let action = match outcome {
        Outcome::Applied => "received",
        Outcome::Conflict(_) => "received_in_conflict",
        Outcome::Rejected(_) => "rejected",
    };
    let after = serde_json::to_value(&envelope.event)?;
    let (entity_type, entity_id) = envelope.event.subject();

    audit::record(
        &Actor::device(&envelope.device_id, &envelope.office_id),
        Change {
            entity_type,
            entity_id,
            action,
            before: None,
            after: Some(&after),
            reason: outcome.reason(),
        },
    )
    .await
}

async fn inbox_head(device_id: &str) -> laravel::Result<ChainHead> {
    let row = db::query!(
        "SELECT sequence, hash FROM sync_inbox WHERE device_id = {device_id} ORDER BY sequence DESC LIMIT 1"
    )
    .select_one()
    .await?;

    head_from(row)
}

async fn outbox_head() -> laravel::Result<ChainHead> {
    let row = db::query!("SELECT sequence, hash FROM sync_outbox ORDER BY sequence DESC LIMIT 1")
        .select_one()
        .await?;

    head_from(row)
}

fn head_from(row: Option<db::AnyRow>) -> laravel::Result<ChainHead> {
    let Some(row) = row else {
        return Ok(ChainHead::genesis());
    };
    let sequence: i64 = row.try_get("sequence")?;

    Ok(ChainHead {
        sequence: sequence as u64,
        hash: row.try_get("hash")?,
    })
}

fn parse(rows: &[String]) -> laravel::Result<Vec<Envelope>> {
    Ok(rows
        .iter()
        .map(|json| serde_json::from_str(json))
        .collect::<Result<Vec<Envelope>, _>>()?)
}

fn refusal(envelope: &Envelope, reason: String) -> Refusal {
    Refusal {
        event_id: envelope.event_id.clone(),
        sequence: envelope.sequence,
        reason,
    }
}
