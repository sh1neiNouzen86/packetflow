//! Single-use QR pairing secret and pairing issuance/consumption.
//!
//! Randomness and hashing use vetted crates in this crate (`rand` for
//! entropy, `sha2` for digests). Callers may still supply their own entropy
//! via `from_entropy` and their own digest via `DigestFn`. The store keeps
//! only the digest of a secret, never the secret itself.

use serde::{Deserialize, Serialize};

use crate::text::{constant_time_eq_32, hex_decode_32, hex_encode};
use crate::DigestFn;

pub const PAIRING_SECRET_LEN: usize = 32;
pub const MAX_OUTSTANDING_PAIRINGS: usize = 16;
pub const MAX_PAIRING_ATTEMPTS: u32 = 3;
pub const MAX_PAIRING_TTL_SECS: u64 = 3600;

/// A single-use pairing secret. Not `Clone`: the value must not be copied
/// around casually. Zeroed on drop. Debug output never shows the bytes.
pub struct PairingSecret {
    bytes: [u8; 32],
}

impl PairingSecret {
    /// Build from 32 bytes of caller-supplied vetted entropy.
    pub fn from_entropy(bytes: [u8; 32]) -> Self {
        Self { bytes }
    }

    /// Generate a fresh secret from the vetted OS RNG (`rand`).
    pub fn generate() -> Self {
        use rand::RngCore;
        let mut bytes = [0u8; 32];
        rand::rng().fill_bytes(&mut bytes);
        Self { bytes }
    }

    /// Digest of the secret with vetted SHA-256 (`sha2`).
    pub fn digest_sha256(&self) -> [u8; 32] {
        crate::sha256_digest(&self.bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.bytes
    }

    pub fn to_hex(&self) -> String {
        hex_encode(&self.bytes)
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        hex_decode_32(s).map(Self::from_entropy)
    }

    /// Digest of the secret with the caller-supplied vetted hash.
    pub fn digest(&self, hasher: &DigestFn) -> [u8; 32] {
        hasher(&self.bytes)
    }
}

impl Drop for PairingSecret {
    fn drop(&mut self) {
        self.bytes = [0u8; 32];
    }
}

impl std::fmt::Debug for PairingSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PairingSecret")
            .field("bytes", &"<redacted 32 bytes>")
            .finish()
    }
}

/// Device ids travel in QR URIs unencoded, so the charset is restricted
/// to URL-safe characters. Length matches the Envelope text bound.
pub fn valid_device_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

/// The payload encoded in the QR code shown by the Host (or Feed): the
/// device id, the hex SHA-256 fingerprint of the presenter's certificate
/// (computed by the caller with `sha2`), and the single-use secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QrPayload {
    pub version: u16,
    pub device_id: String,
    pub fingerprint: String,
    pub secret: String,
}

impl QrPayload {
    pub fn new(
        device_id: String,
        fingerprint: [u8; 32],
        secret: &PairingSecret,
    ) -> Result<Self, String> {
        if !valid_device_id(&device_id) {
            return Err("invalid device id".into());
        }
        Ok(Self {
            version: crate::VERSION,
            device_id,
            fingerprint: hex_encode(&fingerprint),
            secret: secret.to_hex(),
        })
    }

    pub fn encode_uri(&self) -> String {
        format!(
            "packetflow://pair?v={}&device={}&fp={}&secret={}",
            self.version, self.device_id, self.fingerprint, self.secret
        )
    }

    /// Strict bounded URI decode: exact scheme, no unknown or duplicate
    /// keys, all four parameters present, hex fields exactly 64 chars.
    pub fn decode_uri(s: &str) -> Result<Self, String> {
        if s.len() > 1024 {
            return Err("QR payload exceeds 1024 bytes".into());
        }
        let query = s
            .strip_prefix("packetflow://pair?")
            .ok_or_else(|| "QR payload must start with packetflow://pair?".to_string())?;
        let mut version: Option<u16> = None;
        let mut device_id: Option<String> = None;
        let mut fingerprint: Option<String> = None;
        let mut secret: Option<String> = None;
        for pair in query.split('&') {
            let mut parts = pair.splitn(2, '=');
            let key = parts.next().unwrap_or("");
            let value = parts
                .next()
                .ok_or_else(|| "QR parameter without value".to_string())?;
            match key {
                "v" => {
                    if version.is_some() {
                        return Err("duplicate QR parameter v".into());
                    }
                    version = Some(
                        value
                            .parse::<u16>()
                            .map_err(|_| "bad QR version".to_string())?,
                    );
                }
                "device" => {
                    if device_id.is_some() {
                        return Err("duplicate QR parameter device".into());
                    }
                    device_id = Some(value.to_string());
                }
                "fp" => {
                    if fingerprint.is_some() {
                        return Err("duplicate QR parameter fp".into());
                    }
                    fingerprint = Some(value.to_string());
                }
                "secret" => {
                    if secret.is_some() {
                        return Err("duplicate QR parameter secret".into());
                    }
                    secret = Some(value.to_string());
                }
                _ => return Err("unknown QR parameter".into()),
            }
        }
        let payload = Self {
            version: version.ok_or_else(|| "QR payload missing v".to_string())?,
            device_id: device_id.ok_or_else(|| "QR payload missing device".to_string())?,
            fingerprint: fingerprint.ok_or_else(|| "QR payload missing fp".to_string())?,
            secret: secret.ok_or_else(|| "QR payload missing secret".to_string())?,
        };
        payload.validate()?;
        Ok(payload)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != crate::VERSION {
            return Err("unsupported protocol version".into());
        }
        if !valid_device_id(&self.device_id) {
            return Err("invalid device id".into());
        }
        if hex_decode_32(&self.fingerprint).is_none() {
            return Err("fingerprint must be 64 hex characters".into());
        }
        if hex_decode_32(&self.secret).is_none() {
            return Err("secret must be 64 hex characters".into());
        }
        Ok(())
    }

    pub fn secret_value(&self) -> Option<PairingSecret> {
        PairingSecret::from_hex(&self.secret)
    }

    pub fn fingerprint_bytes(&self) -> Option<[u8; 32]> {
        hex_decode_32(&self.fingerprint)
    }
}

struct IssuedPairing {
    device_id: String,
    secret_hash: [u8; 32],
    fingerprint: [u8; 32],
    expires_at_unix: u64,
    attempts: u32,
}

/// Bounded store of outstanding single-use pairings. One pairing per
/// device at a time; consumption removes the entry, so a secret can never
/// be presented twice. Three failed attempts invalidate the pairing.
#[derive(Default)]
pub struct PairingStore {
    issued: Vec<IssuedPairing>,
}

impl PairingStore {
    pub fn new() -> Self {
        Self { issued: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.issued.len()
    }

    pub fn is_empty(&self) -> bool {
        self.issued.is_empty()
    }

    pub fn prune_expired(&mut self, now_unix: u64) {
        self.issued.retain(|e| now_unix <= e.expires_at_unix);
    }

    pub fn issue(
        &mut self,
        device_id: &str,
        fingerprint: [u8; 32],
        secret: &PairingSecret,
        hasher: &DigestFn,
        now_unix: u64,
        ttl_secs: u64,
    ) -> Result<(), String> {
        if !valid_device_id(device_id) {
            return Err("invalid device id".into());
        }
        if ttl_secs == 0 || ttl_secs > MAX_PAIRING_TTL_SECS {
            return Err("pairing TTL must be 1..3600 seconds".into());
        }
        self.prune_expired(now_unix);
        if self.issued.iter().any(|e| e.device_id == device_id) {
            return Err("a pairing is already outstanding for this device".into());
        }
        if self.issued.len() >= MAX_OUTSTANDING_PAIRINGS {
            return Err("too many outstanding pairings".into());
        }
        self.issued.push(IssuedPairing {
            device_id: device_id.to_string(),
            secret_hash: secret.digest(hasher),
            fingerprint,
            expires_at_unix: now_unix.saturating_add(ttl_secs),
            attempts: 0,
        });
        Ok(())
    }

    /// Consume a pairing. On success returns the certificate fingerprint
    /// the presenter must match in the TLS handshake. The entry is removed
    /// in every terminal case (success, expiry, too many attempts).
    pub fn consume(
        &mut self,
        device_id: &str,
        presented: &PairingSecret,
        hasher: &DigestFn,
        now_unix: u64,
    ) -> Result<[u8; 32], String> {
        let presented_hash = presented.digest(hasher);
        let pos = self
            .issued
            .iter()
            .position(|e| e.device_id == device_id)
            .ok_or_else(|| "no outstanding pairing for this device".to_string())?;
        if now_unix > self.issued[pos].expires_at_unix {
            self.issued.remove(pos);
            return Err("pairing expired".into());
        }
        if constant_time_eq_32(&self.issued[pos].secret_hash, &presented_hash) {
            let fingerprint = self.issued[pos].fingerprint;
            self.issued.remove(pos);
            Ok(fingerprint)
        } else {
            self.issued[pos].attempts += 1;
            if self.issued[pos].attempts >= MAX_PAIRING_ATTEMPTS {
                self.issued.remove(pos);
                Err("too many attempts; pairing invalidated".into())
            } else {
                Err("pairing secret mismatch".into())
            }
        }
    }
}
