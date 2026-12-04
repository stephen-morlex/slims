//! Which devices and relays this tier trusts, under which keys, and until when (B2.2, B2.7).

use ladm_domain::{DeviceKind, Enrolment, LandEvent, Revocation};
use laravel::db;
use serde::Serialize;
use sync_core::Keyring;

use crate::actions::audit::{self, Change};
use crate::actions::{downstream, sync};
use crate::support::actor::Actor;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Device {
    pub id: String,
    pub office_id: String,
    pub kind: String,
    pub public_key: String,
    pub enrolled_at: String,
    pub revoked_at: Option<String>,
    pub revoked_after_sequence: Option<i64>,
    pub revoked_reason: Option<String>,
    pub head_sequence: Option<i64>,
    pub last_contact_at: Option<String>,
}

impl Device {
    pub fn is_revoked(&self) -> bool {
        self.revoked_at.is_some()
    }

    pub fn is_relay(&self) -> bool {
        self.kind == "relay"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Enrolled {
    Enrolled,
    AlreadyEnrolled,
    Refused(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Revoked {
    Revoked { after_sequence: u64 },
    AlreadyRevoked,
    UnknownDevice,
}

pub async fn all() -> laravel::Result<Vec<Device>> {
    db::query!(
        "SELECT d.id, d.office_id, d.kind,
                coalesce((SELECT k.public_key FROM device_keys k WHERE k.device_id = d.id
                          ORDER BY k.from_sequence DESC LIMIT 1), d.public_key) AS public_key,
                to_char(d.enrolled_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS enrolled_at,
                to_char(d.revoked_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS revoked_at,
                d.revoked_after_sequence, d.revoked_reason,
                (SELECT max(i.sequence) FROM sync_inbox i WHERE i.device_id = d.id) AS head_sequence,
                to_char((SELECT max(i.received_at) FROM sync_inbox i WHERE i.device_id = d.id) AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS last_contact_at
         FROM devices d
         ORDER BY d.office_id, d.id"
    )
    .select_as()
    .await
}

pub async fn find(device_id: &str) -> laravel::Result<Option<Device>> {
    db::query!(
        "SELECT d.id, d.office_id, d.kind,
                coalesce((SELECT k.public_key FROM device_keys k WHERE k.device_id = d.id
                          ORDER BY k.from_sequence DESC LIMIT 1), d.public_key) AS public_key,
                to_char(d.enrolled_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS enrolled_at,
                to_char(d.revoked_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS revoked_at,
                d.revoked_after_sequence, d.revoked_reason,
                (SELECT max(i.sequence) FROM sync_inbox i WHERE i.device_id = d.id) AS head_sequence,
                to_char((SELECT max(i.received_at) FROM sync_inbox i WHERE i.device_id = d.id) AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS last_contact_at
         FROM devices d
         WHERE d.id = {device_id}"
    )
    .select_one_as()
    .await
}

/// The keys this tier accepts for a device, and its revocation point.
pub async fn keyring(device: &Device) -> laravel::Result<Keyring> {
    let device_id = &device.id;
    let enrolment_key = db::query!("SELECT public_key FROM devices WHERE id = {device_id}")
        .scalar::<String>()
        .await?
        .unwrap_or_default();

    let mut keys = vec![(1, enrolment_key)];
    for row in db::query!("SELECT from_sequence, public_key FROM device_keys WHERE device_id = {device_id}")
        .select()
        .await?
    {
        let from: i64 = row.try_get("from_sequence")?;
        keys.push((from as u64, row.try_get("public_key")?));
    }

    Ok(Keyring {
        keys,
        revoked_after: device.revoked_after_sequence.map(|sequence| sequence as u64),
    })
}

/// Trusts a new device or relay, and tells the tiers above and below.
pub async fn enroll(actor: &Actor, enrolment: &Enrolment) -> laravel::Result<Enrolled> {
    let outcome = apply_enrolment(actor, enrolment).await?;

    if outcome == Enrolled::Enrolled {
        announce(LandEvent::DeviceEnrolled(enrolment.clone())).await?;
    }

    Ok(outcome)
}

/// Stops trusting a lost or compromised device after the last envelope this tier holds from it,
/// unless an earlier point is given (BR-SYN-09).
pub async fn revoke(
    actor: &Actor,
    device_id: &str,
    reason: &str,
    after_sequence: Option<u64>,
) -> laravel::Result<Revoked> {
    let Some(device) = find(device_id).await? else {
        return Ok(Revoked::UnknownDevice);
    };
    let after_sequence = after_sequence.unwrap_or(device.head_sequence.unwrap_or(0) as u64);

    let revocation = Revocation {
        device_id: device_id.to_string(),
        after_sequence,
        reason: reason.to_string(),
    };
    let outcome = apply_revocation(actor, &revocation).await?;

    if matches!(outcome, Revoked::Revoked { .. }) {
        announce(LandEvent::DeviceRevoked(revocation)).await?;
    }

    Ok(outcome)
}

/// Sends a trust change both ways: up through the outbox when there is a tier above, and down
/// through this tier's feed to its relays and devices.
async fn announce(event: LandEvent) -> laravel::Result<()> {
    if crate::config::sync::sync().upstream().is_some() {
        sync::record_locally(event.clone()).await?;
    }
    downstream::publish(event).await?;

    Ok(())
}

pub(crate) async fn apply_enrolment(actor: &Actor, enrolment: &Enrolment) -> laravel::Result<Enrolled> {
    if let Some(existing) = find(&enrolment.device_id).await? {
        if existing.is_revoked() {
            return Ok(Enrolled::Refused(
                "a revoked device cannot be enrolled again; enrol its replacement under a new ID",
            ));
        }
        if existing.public_key == enrolment.public_key && existing.office_id == enrolment.office_id {
            return Ok(Enrolled::AlreadyEnrolled);
        }
        return Ok(Enrolled::Refused("this device ID is enrolled under another key"));
    }
    if !signing::is_public_key(&enrolment.public_key) {
        return Ok(Enrolled::Refused("the public key is not a base64 Ed25519 key"));
    }

    let (device_id, office_id, public_key, kind) = (
        &enrolment.device_id,
        &enrolment.office_id,
        &enrolment.public_key,
        enrolment.kind.as_str(),
    );
    db::query!(
        "INSERT INTO devices (id, office_id, public_key, kind) VALUES ({device_id}, {office_id}, {public_key}, {kind})"
    )
    .insert()
    .await?;

    let after = serde_json::to_value(enrolment)?;
    audit::record(
        actor,
        Change {
            entity_type: "device",
            entity_id: device_id,
            action: "enrolled",
            before: None,
            after: Some(&after),
            reason: None,
        },
    )
    .await?;

    Ok(Enrolled::Enrolled)
}

pub(crate) async fn apply_revocation(actor: &Actor, revocation: &Revocation) -> laravel::Result<Revoked> {
    let (device_id, reason, after) = (
        &revocation.device_id,
        &revocation.reason,
        revocation.after_sequence as i64,
    );
    let now = laravel::now().timestamp();

    let revoked = db::query!(
        "UPDATE devices SET revoked_at = {now}, revoked_after_sequence = {after}, revoked_reason = {reason}
         WHERE id = {device_id} AND revoked_at IS NULL"
    )
    .update()
    .await?;

    if revoked == 0 {
        return Ok(match find(device_id).await? {
            Some(_) => Revoked::AlreadyRevoked,
            None => Revoked::UnknownDevice,
        });
    }

    let after_value = serde_json::to_value(revocation)?;
    audit::record(
        actor,
        Change {
            entity_type: "device",
            entity_id: device_id,
            action: "revoked",
            before: None,
            after: Some(&after_value),
            reason: Some(reason),
        },
    )
    .await?;

    Ok(Revoked::Revoked {
        after_sequence: revocation.after_sequence,
    })
}

/// Records a key a device sealed into its chain; it signs from `from_sequence` on.
pub(crate) async fn add_key(
    device_id: &str,
    office_id: &str,
    from_sequence: u64,
    public_key: &str,
) -> laravel::Result<()> {
    let from = from_sequence as i64;

    db::query!(
        "INSERT INTO device_keys (device_id, from_sequence, public_key) VALUES ({device_id}, {from}, {public_key})
         ON CONFLICT (device_id, from_sequence) DO NOTHING"
    )
    .insert()
    .await?;

    let after = serde_json::json!({ "from_sequence": from_sequence, "public_key": public_key });
    audit::record(
        &Actor::device(device_id, office_id),
        Change {
            entity_type: "device",
            entity_id: device_id,
            action: "key_rotated",
            before: None,
            after: Some(&after),
            reason: None,
        },
    )
    .await
}

pub fn kind(value: &str) -> Option<DeviceKind> {
    match value {
        "tablet" => Some(DeviceKind::Tablet),
        "relay" => Some(DeviceKind::Relay),
        _ => None,
    }
}
