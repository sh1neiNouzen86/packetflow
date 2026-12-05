//! Protocol v1: bounded metadata envelopes plus the M4 authenticated
//! pairing and transport slice: single-use QR pairing secrets, pinned
//! TLS 1.3 identity checks, explicit session grants, bounded versioned
//! binary framing, monotonic sequence/gap/ACK tracking, capped reconnect
//! backoff, and completed-file reconciliation/repair.
//!
//! No TLS handshake, Bonjour/mDNS discovery, or WebSocket stack lives in
//! this crate. Hashing and randomness now use vetted crates in this crate
//! (`sha2` / `rand`); the TLS handshake itself must still be done by
//! `rustls` in the calling app, using the ring provider from `tls::crypto_provider`.
//! Until that handshake wiring exists, no peer is authenticated and no
//! transport here may be called secure. No message starts capture
//! without a live grant.

pub mod backoff;
pub mod framing;
pub mod grants;
pub mod pairing;
pub mod reconcile;
pub mod sequence;
pub mod text;
pub mod tls;

pub use backoff::Backoff;
pub use framing::{Frame, FrameDecoder, FrameKind};
pub use grants::{Grant, GrantStore, Scope};
pub use pairing::{PairingSecret, PairingStore, QrPayload};
pub use reconcile::{FileManifest, Reconciler};
pub use sequence::{AckTracker, InboundSequence, Observation};
pub use tls::{AuthenticatedPeer, PinnedIdentity, TransportSecurity};

/// A vetted digest function supplied by the caller: 32-byte digest of the
/// input (SHA-256 via `sha2` in production). Callers may pass `sha256_digest`
/// directly as the `DigestFn`.
pub type DigestFn = dyn Fn(&[u8]) -> [u8; 32];

/// SHA-256 of the input, via vetted `sha2`.
pub fn sha256_digest(data: &[u8]) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(data).into()
}

use serde::{Deserialize, Serialize};
pub const VERSION: u16 = 1;
pub const MAX_METADATA_BYTES: usize = 65_536;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub version: u16,
    pub request_id: String,
    pub message: Message,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum Message {
    Hello {
        device_id: String,
    },
    StartCapture {
        session_id: String,
    },
    StopCapture {
        session_id: String,
    },
    PacketBatch {
        session_id: String,
        sequence: u64,
        packet_count: u16,
        binary_bytes: u32,
    },
    SessionMetadata {
        session_id: String,
        attribution: Option<packet_core::Attribution>,
    },
    CaptureComplete {
        session_id: String,
        file_id: String,
        byte_length: u64,
    },
    ExportRequest {
        session_id: String,
        filter_id: String,
    },
    Ack {
        acknowledged_request_id: String,
    },
    Error {
        code: String,
        message: String,
    },
}
impl Envelope {
    /// Bounded typed metadata parsing. Packet text is data, never instructions.
    /// This validates a schema, not peer identity or session-control permission.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_METADATA_BYTES {
            return Err("metadata exceeds 64 KiB".into());
        }
        let envelope: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        envelope.validate()?;
        Ok(envelope)
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_METADATA_BYTES {
            return Err("metadata exceeds 64 KiB".into());
        }
        Ok(bytes)
    }
    pub fn validate(&self) -> Result<(), String> {
        fn text(s: &str) -> Result<(), String> {
            if s.trim().is_empty() || s.len() > 256 {
                Err("field must contain 1..256 bytes".into())
            } else {
                Ok(())
            }
        }
        if self.version != VERSION {
            return Err("unsupported protocol version".into());
        }
        text(&self.request_id)?;
        match &self.message {
            Message::Hello { device_id } => text(device_id),
            Message::StartCapture { session_id } | Message::StopCapture { session_id } => {
                text(session_id)
            }
            Message::PacketBatch {
                session_id,
                packet_count,
                binary_bytes,
                ..
            } => {
                text(session_id)?;
                if *packet_count == 0 || *packet_count > 256 || *binary_bytes > 1_048_576 {
                    return Err("invalid binary batch bounds".into());
                }
                Ok(())
            }
            Message::SessionMetadata {
                session_id,
                attribution,
            } => {
                text(session_id)?;
                if let Some(a) = attribution {
                    a.validate().map_err(str::to_string)?;
                }
                Ok(())
            }
            Message::CaptureComplete {
                session_id,
                file_id,
                ..
            } => {
                text(session_id)?;
                text(file_id)
            }
            Message::ExportRequest {
                session_id,
                filter_id,
            } => {
                text(session_id)?;
                text(filter_id)
            }
            Message::Ack {
                acknowledged_request_id,
            } => text(acknowledged_request_id),
            Message::Error { code, message } => {
                text(code)?;
                text(message)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_metadata_round_trip() {
        let e = Envelope {
            version: VERSION,
            request_id: "request-1".into(),
            message: Message::StartCapture {
                session_id: "session-1".into(),
            },
        };
        let bytes = e.encode().unwrap();
        assert!(String::from_utf8_lossy(&bytes).contains("START_CAPTURE"));
        assert_eq!(Envelope::decode(&bytes).unwrap(), e);
    }
    #[test]
    fn rejects_versions_unknown_fields_and_unbounded_results() {
        assert!(Envelope::decode(&vec![b' '; MAX_METADATA_BYTES + 1]).is_err());
        let mut e = Envelope {
            version: 2,
            request_id: "r".into(),
            message: Message::Hello {
                device_id: "d".into(),
            },
        };
        assert!(e.encode().is_err());
        e.version = VERSION;
        e.request_id.clear();
        assert!(e.encode().is_err());
        assert!(Envelope::decode(br#"{"version":1,"request_id":"r","message":{"type":"HELLO","device_id":"d","shell":"anything"}}"#).is_err());
    }
}
