//! Store-and-forward sync: signed, hash-chained event envelopes that travel in bundles over any link,
//! including an encrypted USB courier when there is no link at all.

use ladm_domain::{KeyRotation, LandEvent};
use serde::{Deserialize, Serialize};
use signing::DeviceKey;

pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// One recorded event, chained to the previous event from the same device and signed by it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub event_id: String,
    pub device_id: String,
    pub office_id: String,
    pub sequence: u64,
    pub recorded_at: String,
    pub prev_hash: String,
    pub event: LandEvent,
    pub hash: String,
    pub signature: String,
}

#[derive(Serialize)]
struct Unsealed<'a> {
    event_id: &'a str,
    device_id: &'a str,
    office_id: &'a str,
    sequence: u64,
    recorded_at: &'a str,
    prev_hash: &'a str,
    event: &'a LandEvent,
}

impl Envelope {
    fn content_hash(&self) -> String {
        let unsealed = Unsealed {
            event_id: &self.event_id,
            device_id: &self.device_id,
            office_id: &self.office_id,
            sequence: self.sequence,
            recorded_at: &self.recorded_at,
            prev_hash: &self.prev_hash,
            event: &self.event,
        };
        let bytes = serde_json::to_vec(&unsealed).expect("envelopes always serialize");

        signing::sha256_hex(&bytes)
    }
}

/// The last event a receiver holds from one device, or the genesis point before any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainHead {
    pub sequence: u64,
    pub hash: String,
}

impl ChainHead {
    pub fn genesis() -> Self {
        Self {
            sequence: 0,
            hash: GENESIS_HASH.to_string(),
        }
    }
}

/// A device's outbox: it seals each new event onto the end of its chain.
pub struct Outbox {
    pub device_id: String,
    pub office_id: String,
    pub head: ChainHead,
    key: DeviceKey,
}

impl Outbox {
    pub fn new(device_id: impl Into<String>, office_id: impl Into<String>, key: DeviceKey, head: ChainHead) -> Self {
        Self {
            device_id: device_id.into(),
            office_id: office_id.into(),
            head,
            key,
        }
    }

    pub fn seal(&mut self, event: LandEvent, recorded_at: impl Into<String>) -> Envelope {
        let mut envelope = Envelope {
            event_id: uuid::Uuid::new_v4().to_string(),
            device_id: self.device_id.clone(),
            office_id: self.office_id.clone(),
            sequence: self.head.sequence + 1,
            recorded_at: recorded_at.into(),
            prev_hash: self.head.hash.clone(),
            event,
            hash: String::new(),
            signature: String::new(),
        };
        envelope.hash = envelope.content_hash();
        envelope.signature = self.key.sign(envelope.hash.as_bytes());

        self.head = ChainHead {
            sequence: envelope.sequence,
            hash: envelope.hash.clone(),
        };

        envelope
    }

    /// Seals a key rotation under the current key, then signs every later envelope with `new_key`.
    pub fn rotate(&mut self, new_key: DeviceKey, recorded_at: impl Into<String>) -> Envelope {
        let rotation = LandEvent::KeyRotated(KeyRotation {
            public_key: new_key.public_key_base64(),
        });
        let envelope = self.seal(rotation, recorded_at);
        self.key = new_key;

        envelope
    }
}

/// The public keys a receiver trusts for one device, and where its trust ends.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Keyring {
    /// Each key with the first sequence it signs, in any order.
    pub keys: Vec<(u64, String)>,
    /// Set once the device is revoked: envelopes after this sequence are refused.
    pub revoked_after: Option<u64>,
}

impl Keyring {
    pub fn single(public_key: impl Into<String>) -> Self {
        Self {
            keys: vec![(1, public_key.into())],
            revoked_after: None,
        }
    }

    /// The key that signs the envelope at `sequence`.
    pub fn key_for(&self, sequence: u64) -> Option<&str> {
        self.keys
            .iter()
            .filter(|(from, _)| *from <= sequence)
            .max_by_key(|(from, _)| *from)
            .map(|(_, key)| key.as_str())
    }
}

/// A batch of envelopes from one device, as sent over the network or written to a courier USB stick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bundle {
    pub device_id: String,
    pub envelopes: Vec<Envelope>,
}

impl Bundle {
    pub fn to_courier_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("bundles always serialize")
    }

    pub fn from_courier_bytes(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum ChainError {
    #[error("envelope {sequence} belongs to device {found}, not this bundle's device")]
    WrongDevice { sequence: u64, found: String },
    #[error("expected envelope {expected} but found {found}; resend from {expected}")]
    Gap { expected: u64, found: u64 },
    #[error("envelope {sequence} does not link to the previous envelope")]
    BrokenLink { sequence: u64 },
    #[error("envelope {sequence} was altered after it was sealed")]
    Tampered { sequence: u64 },
    #[error("envelope {sequence} is not signed by the enrolled device key")]
    BadSignature { sequence: u64 },
    #[error("envelope {sequence} was signed after the device was revoked")]
    Revoked { sequence: u64 },
}

/// The result of checking a bundle against what the receiver already holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Verified {
    /// Envelopes that extend the chain, in order, each checked for linkage, hash and signature.
    pub fresh: Vec<Envelope>,
    /// Envelopes the receiver already had; resends over a flaky link are expected and harmless.
    pub duplicates: usize,
    /// The receiver's head once the fresh envelopes are applied.
    pub head: ChainHead,
    /// Why verification stopped early, if it did; the fresh envelopes before it are still valid.
    pub stopped: Option<ChainError>,
}

/// Checks a bundle against the receiver's current head for the device.
///
/// Verification keeps every valid envelope up to the first problem, so a bundle cut short or
/// partly corrupted on a bad link still delivers what arrived intact.
/// A sealed key rotation takes effect from the next envelope, and a revoked device's envelopes
/// after its revocation point are refused (BR-SYN-09).
pub fn verify(bundle: &Bundle, keyring: &Keyring, after: &ChainHead) -> Verified {
    let mut keyring = keyring.clone();
    let mut envelopes: Vec<&Envelope> = bundle.envelopes.iter().collect();
    envelopes.sort_by_key(|envelope| envelope.sequence);

    let mut head = after.clone();
    let mut fresh = Vec::new();
    let mut duplicates = 0;
    let mut stopped = None;

    for envelope in envelopes {
        if envelope.sequence <= head.sequence {
            duplicates += 1;
            continue;
        }

        if let Err(error) = check(envelope, &bundle.device_id, &keyring, &head) {
            stopped = Some(error);
            break;
        }

        if let LandEvent::KeyRotated(rotation) = &envelope.event {
            keyring.keys.push((envelope.sequence + 1, rotation.public_key.clone()));
        }

        head = ChainHead {
            sequence: envelope.sequence,
            hash: envelope.hash.clone(),
        };
        fresh.push(envelope.clone());
    }

    Verified {
        fresh,
        duplicates,
        head,
        stopped,
    }
}

fn check(envelope: &Envelope, device_id: &str, keyring: &Keyring, head: &ChainHead) -> Result<(), ChainError> {
    let sequence = envelope.sequence;

    if keyring.revoked_after.is_some_and(|last| sequence > last) {
        return Err(ChainError::Revoked { sequence });
    }

    if envelope.device_id != device_id {
        return Err(ChainError::WrongDevice {
            sequence,
            found: envelope.device_id.clone(),
        });
    }

    if sequence != head.sequence + 1 {
        return Err(ChainError::Gap {
            expected: head.sequence + 1,
            found: sequence,
        });
    }

    if envelope.prev_hash != head.hash {
        return Err(ChainError::BrokenLink { sequence });
    }

    if envelope.content_hash() != envelope.hash {
        return Err(ChainError::Tampered { sequence });
    }

    let public_key = keyring.key_for(sequence).ok_or(ChainError::BadSignature { sequence })?;

    signing::verify(public_key, envelope.hash.as_bytes(), &envelope.signature)
        .map_err(|_| ChainError::BadSignature { sequence })
}

/// What one tier hands another by USB stick when there is no link: bundles going up, the
/// downstream feed and receipts going down.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CourierPackage {
    pub from: String,
    pub to: String,
    pub created_at: String,
    /// Device and relay bundles for the recipient to receive.
    pub bundles: Vec<Bundle>,
    /// The sender's downstream feed, for a lower tier to apply.
    pub downstream: Option<Bundle>,
    /// The chain heads the sender holds, per device, so the recipient can mark them forwarded.
    pub receipts: Vec<CourierReceipt>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourierReceipt {
    pub device_id: String,
    pub head_sequence: u64,
}

#[derive(Serialize, Deserialize)]
struct Signed {
    package: String,
    signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CourierError {
    #[error("the package is not addressed to this tier or was altered on the way")]
    Unreadable,
    #[error("the package is not signed by the tier it claims to come from")]
    BadSignature,
}

impl CourierPackage {
    /// Signs the package with the sender's key and encrypts it to the recipient's public key.
    pub fn seal(&self, sender: &DeviceKey, recipient_public_key: &str) -> Result<Vec<u8>, signing::SigningError> {
        let package = serde_json::to_string(self).expect("packages always serialize");
        let signature = sender.sign(package.as_bytes());
        let signed = serde_json::to_vec(&Signed { package, signature }).expect("packages always serialize");

        signing::seal_for(recipient_public_key, &signed)
    }

    /// Decrypts a package with the recipient's key, then checks the sender's signature with
    /// whatever key `sender_key` finds for the package's `from`.
    pub fn open(
        sealed: &[u8],
        recipient: &DeviceKey,
        sender_key: impl FnOnce(&str) -> Option<String>,
    ) -> Result<Self, CourierError> {
        let opened = recipient.open(sealed).map_err(|_| CourierError::Unreadable)?;
        let signed: Signed = serde_json::from_slice(&opened).map_err(|_| CourierError::Unreadable)?;
        let package: Self = serde_json::from_str(&signed.package).map_err(|_| CourierError::Unreadable)?;

        let key = sender_key(&package.from).ok_or(CourierError::BadSignature)?;
        signing::verify(&key, signed.package.as_bytes(), &signed.signature).map_err(|_| CourierError::BadSignature)?;

        Ok(package)
    }
}

#[cfg(test)]
mod tests {
    use ladm_domain::{LandClass, Parcel, SurveyMethod};

    use super::*;

    fn parcel_event(n: u64) -> LandEvent {
        LandEvent::ParcelRecorded(Parcel {
            parcel_id: format!("parcel-{n}"),
            land_class: LandClass::Community,
            survey_method: SurveyMethod::HandheldGps,
            boundary_wkt: format!("POLYGON(({n} 0,{n}.001 0,{n}.001 0.001,{n} 0.001,{n} 0))"),
            county: "Terekeka".into(),
            payam: "Gemmaiza".into(),
            accuracy_m: None,
        })
    }

    fn device_with_events(count: u64) -> (String, Vec<Envelope>) {
        let key = DeviceKey::generate().unwrap();
        let public_key = key.public_key_base64();
        let mut outbox = Outbox::new("tablet-7", "terekeka-county", key, ChainHead::genesis());

        let envelopes = (1..=count)
            .map(|n| outbox.seal(parcel_event(n), "2026-12-04T10:00:00Z"))
            .collect();

        (public_key, envelopes)
    }

    fn bundle(envelopes: &[Envelope]) -> Bundle {
        Bundle {
            device_id: "tablet-7".into(),
            envelopes: envelopes.to_vec(),
        }
    }

    #[test]
    fn a_clean_bundle_extends_the_chain() {
        let (public_key, envelopes) = device_with_events(3);

        let bundle = bundle(&envelopes);
        let verified = verify(&bundle, &Keyring::single(&public_key), &ChainHead::genesis());

        assert_eq!(verified.fresh.len(), 3);
        assert_eq!(verified.head.sequence, 3);
        assert_eq!(verified.stopped, None);
    }

    #[test]
    fn resent_envelopes_are_counted_as_duplicates() {
        let (public_key, envelopes) = device_with_events(3);
        let first = verify(
            &bundle(&envelopes[..2]),
            &Keyring::single(&public_key),
            &ChainHead::genesis(),
        );

        let resend = bundle(&envelopes);
        let second = verify(&resend, &Keyring::single(&public_key), &first.head);

        assert_eq!(second.duplicates, 2);
        assert_eq!(second.fresh.len(), 1);
        assert_eq!(second.head.sequence, 3);
    }

    #[test]
    fn a_missing_envelope_stops_at_the_gap() {
        let (public_key, envelopes) = device_with_events(4);

        let holed = bundle(&[envelopes[0].clone(), envelopes[2].clone(), envelopes[3].clone()]);
        let verified = verify(&holed, &Keyring::single(&public_key), &ChainHead::genesis());

        assert_eq!(verified.fresh.len(), 1);
        assert_eq!(verified.stopped, Some(ChainError::Gap { expected: 2, found: 3 }));
    }

    #[test]
    fn an_altered_event_is_detected() {
        let (public_key, mut envelopes) = device_with_events(2);
        if let LandEvent::ParcelRecorded(parcel) = &mut envelopes[1].event {
            parcel.boundary_wkt = "POLYGON((0 0,9 0,9 9,0 9,0 0))".into();
        }

        let verified = verify(
            &bundle(&envelopes),
            &Keyring::single(&public_key),
            &ChainHead::genesis(),
        );

        assert_eq!(verified.fresh.len(), 1);
        assert_eq!(verified.stopped, Some(ChainError::Tampered { sequence: 2 }));
    }

    #[test]
    fn another_devices_key_is_rejected() {
        let (_, envelopes) = device_with_events(1);
        let impostor = DeviceKey::generate().unwrap().public_key_base64();

        let verified = verify(&bundle(&envelopes), &Keyring::single(&impostor), &ChainHead::genesis());

        assert_eq!(verified.stopped, Some(ChainError::BadSignature { sequence: 1 }));
    }

    #[test]
    fn bundles_survive_the_usb_courier() {
        let (public_key, envelopes) = device_with_events(2);
        let bytes = bundle(&envelopes).to_courier_bytes();

        let restored = Bundle::from_courier_bytes(&bytes).unwrap();

        assert_eq!(
            verify(&restored, &Keyring::single(&public_key), &ChainHead::genesis())
                .fresh
                .len(),
            2
        );
    }

    /// Simulates a bad link: chunks arrive shuffled, some twice, some never, and the sender
    /// retries from the receiver's reported head. The receiver must end with the full chain.
    #[test]
    fn delivery_over_a_bad_link_converges() {
        let (public_key, envelopes) = device_with_events(60);
        let mut head = ChainHead::genesis();
        let mut rng = Lcg(7);
        let mut rounds = 0;

        while head.sequence < 60 {
            rounds += 1;
            assert!(rounds < 200, "sync did not converge");

            let from = head.sequence as usize;
            let mut chunk: Vec<Envelope> = envelopes[from..(from + 8).min(60)].to_vec();

            match rng.next() % 5 {
                0 => continue,
                1 => chunk.truncate(rng.next() as usize % chunk.len()),
                2 => chunk.reverse(),
                3 => {
                    chunk.remove(rng.next() as usize % chunk.len());
                }
                _ => {}
            }
            if rng.next().is_multiple_of(3) && from > 0 {
                chunk.push(envelopes[from - 1].clone());
            }

            let verified = verify(&bundle(&chunk), &Keyring::single(&public_key), &head);
            head = verified.head;
        }

        assert_eq!(head.hash, envelopes[59].hash);
    }

    #[test]
    fn a_rotated_key_signs_everything_after_the_rotation() {
        let old = DeviceKey::generate().unwrap();
        let keyring = Keyring::single(old.public_key_base64());
        let mut outbox = Outbox::new("tablet-7", "terekeka-county", old, ChainHead::genesis());

        let first = outbox.seal(parcel_event(1), "2026-12-04T10:00:00Z");
        let rotation = outbox.rotate(DeviceKey::generate().unwrap(), "2026-12-04T10:01:00Z");
        let third = outbox.seal(parcel_event(3), "2026-12-04T10:02:00Z");

        let verified = verify(&bundle(&[first, rotation, third]), &keyring, &ChainHead::genesis());

        assert_eq!(verified.stopped, None);
        assert_eq!(verified.head.sequence, 3);
    }

    #[test]
    fn the_old_key_is_refused_after_a_rotation() {
        let old = DeviceKey::generate().unwrap();
        let thief = DeviceKey::from_base64(&old.secret_base64()).unwrap();
        let keyring = Keyring::single(old.public_key_base64());
        let mut outbox = Outbox::new("tablet-7", "terekeka-county", old, ChainHead::genesis());
        let rotation = outbox.rotate(DeviceKey::generate().unwrap(), "2026-12-04T10:00:00Z");

        let mut stolen = Outbox::new("tablet-7", "terekeka-county", thief, outbox.head.clone());
        let forged = stolen.seal(parcel_event(2), "2026-12-04T10:05:00Z");

        let verified = verify(&bundle(&[rotation, forged]), &keyring, &ChainHead::genesis());

        assert_eq!(verified.fresh.len(), 1);
        assert_eq!(verified.stopped, Some(ChainError::BadSignature { sequence: 2 }));
    }

    #[test]
    fn a_revoked_device_is_refused_after_its_revocation_point() {
        let (public_key, envelopes) = device_with_events(4);
        let keyring = Keyring {
            revoked_after: Some(2),
            ..Keyring::single(public_key)
        };

        let verified = verify(&bundle(&envelopes), &keyring, &ChainHead::genesis());

        assert_eq!(verified.fresh.len(), 2);
        assert_eq!(verified.stopped, Some(ChainError::Revoked { sequence: 3 }));
    }

    #[test]
    fn a_courier_package_opens_only_for_its_recipient_and_checks_its_sender() {
        let relay = DeviceKey::generate().unwrap();
        let state = DeviceKey::generate().unwrap();
        let (_, envelopes) = device_with_events(2);
        let package = CourierPackage {
            from: "juba-relay".into(),
            to: "ces-hub".into(),
            created_at: "2026-12-04T10:00:00Z".into(),
            bundles: vec![bundle(&envelopes)],
            ..CourierPackage::default()
        };

        let sealed = package.seal(&relay, &state.public_key_base64()).unwrap();

        let relay_key = relay.public_key_base64();
        let opened = CourierPackage::open(&sealed, &state, |from| {
            (from == "juba-relay").then(|| relay_key.clone())
        });
        assert_eq!(opened, Ok(package));

        let impostor = DeviceKey::generate().unwrap().public_key_base64();
        assert_eq!(
            CourierPackage::open(&sealed, &state, |_| Some(impostor)),
            Err(CourierError::BadSignature)
        );
        assert_eq!(
            CourierPackage::open(&sealed, &relay, |_| Some(relay_key.clone())),
            Err(CourierError::Unreadable)
        );
    }

    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }
    }
}
