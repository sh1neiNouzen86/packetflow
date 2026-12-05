//! Pinned TLS 1.3 identity: verification of a peer certificate fingerprint.
//!
//! This crate performs no TLS handshake and no certificate parsing.
//! The handshake must be done by `rustls`, configured for TLS 1.3 only
//! from the ring provider returned by `crypto_provider`; the rustls verifier
//! hands this module the negotiated version and the peer certificate
//! fingerprint (SHA-256 of the DER, via `fingerprint_der`), and this module
//! checks it against the fingerprint exchanged over the single-use QR
//! pairing channel. Until that wiring exists, no peer is authenticated and
//! no transport in this crate may be called secure.
//! Plaintext transport is never labelled secure anywhere in this crate.

use crate::text::{constant_time_eq_32, hex_decode_32, hex_encode};

/// SHA-256 fingerprint of a certificate DER, computed with vetted `sha2`.
pub fn fingerprint_der(der: &[u8]) -> [u8; 32] {
    crate::sha256_digest(der)
}

/// The `ring`-backed rustls crypto provider for TLS 1.3 handshakes.
/// Callers build their rustls config from this; this crate performs no
/// handshake itself.
///
/// `ring::default_provider` is deprecated since rustls 0.23.48 solely
/// because `ring` has no post-quantum key exchange; it remains the only
/// public way to obtain the `ring` provider (`Ring` is private, so the
/// builder cannot reproduce it). `ring` is the pinned provider for this
/// crate, so the deprecation is allowed here deliberately; revisit if
/// the provider ever switches to `aws-lc-rs`.
#[allow(deprecated)]
pub fn crypto_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// The only TLS version this protocol accepts.
pub const TLS_REQUIRED_VERSION: &str = "TLSv1.3";

/// A certificate fingerprint exchanged out of band (QR pairing) and pinned
/// for one peer. The fingerprint itself is opaque 32 bytes computed by the
/// caller with a vetted hash; this type only stores and compares it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinnedIdentity {
    pub fingerprint: [u8; 32],
}

impl PinnedIdentity {
    pub fn new(fingerprint: [u8; 32]) -> Self {
        Self { fingerprint }
    }

    pub fn from_fingerprint_hex(s: &str) -> Result<Self, String> {
        hex_decode_32(s)
            .map(Self::new)
            .ok_or_else(|| "fingerprint must be 64 hex characters".to_string())
    }

    pub fn fingerprint_hex(&self) -> String {
        hex_encode(&self.fingerprint)
    }

    /// Constant-time comparison against a peer fingerprint supplied by the
    /// TLS stack. Returns false for any mismatch; never panics.
    pub fn matches_fingerprint(&self, peer_fingerprint: &[u8; 32]) -> bool {
        constant_time_eq_32(&self.fingerprint, peer_fingerprint)
    }
}

/// Reject any negotiated version that is not TLS 1.3. The version string
/// comes from the TLS stack (`rustls` reports `TLSv1.3`); anything else,
/// including TLS 1.2 or plaintext, fails closed.
pub fn require_tls13(negotiated_version: &str) -> Result<(), String> {
    match negotiated_version {
        "TLSv1.3" | "TLS 1.3" => Ok(()),
        other => Err(format!("refusing non-TLS-1.3 transport: {other}")),
    }
}

/// Whether a channel carries an authenticated peer. There is no
/// `Unauthenticated`-is-secure state: only `AuthenticatedTls13` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportSecurity {
    /// No peer authentication has happened. Must never be treated as secure.
    Unauthenticated,
    /// TLS 1.3 handshake completed and the peer fingerprint matched the pin.
    AuthenticatedTls13(PinnedIdentity),
}

impl TransportSecurity {
    pub fn is_authenticated(&self) -> bool {
        matches!(self, Self::AuthenticatedTls13(_))
    }

    pub fn identity(&self) -> Option<PinnedIdentity> {
        match self {
            Self::AuthenticatedTls13(id) => Some(*id),
            Self::Unauthenticated => None,
        }
    }
}

/// A peer that completed pairing and a pinned TLS 1.3 handshake. The only
/// constructor path: a consumed single-use pairing fingerprint plus a
/// matching peer fingerprint from the TLS stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthenticatedPeer {
    pub device_id: String,
    pub identity: PinnedIdentity,
    pub paired_at_unix: u64,
}

/// Authenticate a peer after pairing. Fails closed on version, fingerprint
/// mismatch, or an invalid device id. This does not perform a handshake;
/// the caller must have run one via `rustls` first.
pub fn authenticate(
    device_id: &str,
    paired_fingerprint: [u8; 32],
    negotiated_version: &str,
    peer_fingerprint: &[u8; 32],
    now_unix: u64,
) -> Result<AuthenticatedPeer, String> {
    if !crate::pairing::valid_device_id(device_id) {
        return Err("invalid device id".into());
    }
    require_tls13(negotiated_version)?;
    let identity = PinnedIdentity::new(paired_fingerprint);
    if !identity.matches_fingerprint(peer_fingerprint) {
        return Err("peer certificate fingerprint does not match the pairing pin".into());
    }
    Ok(AuthenticatedPeer {
        device_id: device_id.to_string(),
        identity,
        paired_at_unix: now_unix,
    })
}
