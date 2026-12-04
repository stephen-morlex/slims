//! Device keys, signatures and hashes for tamper-evident records.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SigningError {
    #[error("the key is not a valid base64 Ed25519 key")]
    InvalidKey,
    #[error("the signature is malformed")]
    MalformedSignature,
    #[error("the signature does not match the message")]
    BadSignature,
    #[error("no secure random source is available")]
    NoRandomness,
    #[error("the sealed package is not addressed to this key or was altered")]
    CannotOpen,
}

/// The key pair a device or office holds after enrollment; it signs every record it creates.
pub struct DeviceKey(SigningKey);

impl DeviceKey {
    pub fn generate() -> Result<Self, SigningError> {
        let mut secret = [0u8; 32];
        getrandom::fill(&mut secret).map_err(|_| SigningError::NoRandomness)?;

        Ok(Self(SigningKey::from_bytes(&secret)))
    }

    pub fn from_base64(secret: &str) -> Result<Self, SigningError> {
        let bytes: [u8; 32] = STANDARD
            .decode(secret.trim())
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(SigningError::InvalidKey)?;

        Ok(Self(SigningKey::from_bytes(&bytes)))
    }

    pub fn secret_base64(&self) -> String {
        STANDARD.encode(self.0.to_bytes())
    }

    pub fn public_key_base64(&self) -> String {
        STANDARD.encode(self.0.verifying_key().to_bytes())
    }

    pub fn sign(&self, message: &[u8]) -> String {
        STANDARD.encode(self.0.sign(message).to_bytes())
    }

    /// Opens a package [sealed](seal_for) to this key's public key.
    pub fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, SigningError> {
        let rest = sealed.strip_prefix(SEALED_MAGIC).ok_or(SigningError::CannotOpen)?;
        if rest.len() < 32 + 12 + 16 {
            return Err(SigningError::CannotOpen);
        }
        let (ephemeral, rest) = rest.split_at(32);
        let (nonce, ciphertext) = rest.split_at(12);
        let ephemeral: [u8; 32] = ephemeral.try_into().expect("split at 32");
        let nonce: [u8; 12] = nonce.try_into().expect("split at 12");

        let shared = x25519_dalek::x25519(self.0.to_scalar_bytes(), ephemeral);
        let recipient = self.0.verifying_key().to_montgomery().to_bytes();
        let cipher = courier_cipher(&shared, &ephemeral, &recipient);

        cipher
            .decrypt(&Nonce::from(nonce), ciphertext)
            .map_err(|_| SigningError::CannotOpen)
    }
}

const SEALED_MAGIC: &[u8] = b"SLIMS-SEALED-1\n";

/// Encrypts bytes so only the holder of `recipient_public_key`'s secret key can read them, for a
/// USB courier that may be lost or copied on the way.
///
/// Uses an ephemeral X25519 exchange against the recipient's Ed25519 key, HKDF-SHA256 and
/// ChaCha20-Poly1305, so any change to the ciphertext makes it unreadable.
pub fn seal_for(recipient_public_key: &str, plaintext: &[u8]) -> Result<Vec<u8>, SigningError> {
    let recipient = verifying_key(recipient_public_key)?.to_montgomery().to_bytes();

    let mut ephemeral_secret = [0u8; 32];
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut ephemeral_secret).map_err(|_| SigningError::NoRandomness)?;
    getrandom::fill(&mut nonce).map_err(|_| SigningError::NoRandomness)?;

    let ephemeral = x25519_dalek::x25519(ephemeral_secret, x25519_dalek::X25519_BASEPOINT_BYTES);
    let shared = x25519_dalek::x25519(ephemeral_secret, recipient);
    let cipher = courier_cipher(&shared, &ephemeral, &recipient);
    let ciphertext = cipher
        .encrypt(&Nonce::from(nonce), plaintext)
        .map_err(|_| SigningError::CannotOpen)?;

    Ok([SEALED_MAGIC, &ephemeral, &nonce, &ciphertext].concat())
}

fn courier_cipher(shared: &[u8; 32], ephemeral: &[u8; 32], recipient: &[u8; 32]) -> ChaCha20Poly1305 {
    let mut key = [0u8; 32];
    Hkdf::<Sha256>::new(Some(&[ephemeral.as_slice(), recipient.as_slice()].concat()), shared)
        .expand(b"slims courier v1", &mut key)
        .expect("32 bytes is a valid HKDF-SHA256 length");

    ChaCha20Poly1305::new(&key.into())
}

fn verifying_key(public_key: &str) -> Result<VerifyingKey, SigningError> {
    let key_bytes: [u8; 32] = STANDARD
        .decode(public_key.trim())
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(SigningError::InvalidKey)?;

    VerifyingKey::from_bytes(&key_bytes).map_err(|_| SigningError::InvalidKey)
}

pub fn verify(public_key: &str, message: &[u8], signature: &str) -> Result<(), SigningError> {
    let key = verifying_key(public_key)?;

    let signature_bytes: [u8; 64] = STANDARD
        .decode(signature)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(SigningError::MalformedSignature)?;

    key.verify(message, &Signature::from_bytes(&signature_bytes))
        .map_err(|_| SigningError::BadSignature)
}

/// Whether `public_key` is a base64 Ed25519 public key.
pub fn is_public_key(public_key: &str) -> bool {
    verifying_key(public_key).is_ok()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_verify_with_the_public_key() {
        let key = DeviceKey::generate().unwrap();
        let signature = key.sign(b"parcel 42");

        assert_eq!(verify(&key.public_key_base64(), b"parcel 42", &signature), Ok(()));
    }

    #[test]
    fn a_changed_message_fails_verification() {
        let key = DeviceKey::generate().unwrap();
        let signature = key.sign(b"parcel 42");

        assert_eq!(
            verify(&key.public_key_base64(), b"parcel 43", &signature),
            Err(SigningError::BadSignature)
        );
    }

    #[test]
    fn keys_round_trip_through_base64() {
        let key = DeviceKey::generate().unwrap();
        let restored = DeviceKey::from_base64(&key.secret_base64()).unwrap();

        assert_eq!(key.public_key_base64(), restored.public_key_base64());
    }

    #[test]
    fn only_the_recipient_opens_a_sealed_package() {
        let state = DeviceKey::generate().unwrap();
        let stranger = DeviceKey::generate().unwrap();

        let sealed = seal_for(&state.public_key_base64(), b"bundle bytes").unwrap();

        assert_eq!(state.open(&sealed).unwrap(), b"bundle bytes");
        assert_eq!(stranger.open(&sealed), Err(SigningError::CannotOpen));
        assert!(!sealed.windows(12).any(|window| window == b"bundle bytes"));
    }

    #[test]
    fn an_altered_sealed_package_cannot_be_opened() {
        let state = DeviceKey::generate().unwrap();
        let mut sealed = seal_for(&state.public_key_base64(), b"bundle bytes").unwrap();

        let last = sealed.len() - 1;
        sealed[last] ^= 1;

        assert_eq!(state.open(&sealed), Err(SigningError::CannotOpen));
    }
}
