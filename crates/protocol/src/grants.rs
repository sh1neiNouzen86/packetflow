//! Explicit session-control grants.
//!
//! No control message starts capture, moves a batch, or exports anything
//! unless a live, unrevoked grant for that device and session carries the
//! scope the message needs. Grants are issued only after pairing and
//! authentication (see `pairing` and `tls`); this module enforces them.
//! Everything fails closed: unknown device, unknown session, expired or
//! revoked grant, or missing scope is a refusal, never a default allow.

use crate::{Envelope, Message};

pub const MAX_GRANTS: usize = 64;

/// What a grant permits within one session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Scope {
    StartCapture,
    StopCapture,
    ReceiveBatches,
    RequestExport,
    ReceiveCompletedFile,
}

impl Scope {
    /// The scope a control message needs, if any. `HELLO`, `ACK` and
    /// `ERROR` need none; `SESSION_METADATA` needs no specific scope but
    /// is still bound to a live grant for its session (see `authorize`).
    pub fn for_message(message: &Message) -> Option<Scope> {
        match message {
            Message::StartCapture { .. } => Some(Scope::StartCapture),
            Message::StopCapture { .. } => Some(Scope::StopCapture),
            Message::PacketBatch { .. } => Some(Scope::ReceiveBatches),
            Message::ExportRequest { .. } => Some(Scope::RequestExport),
            Message::CaptureComplete { .. } => Some(Scope::ReceiveCompletedFile),
            Message::Hello { .. }
            | Message::SessionMetadata { .. }
            | Message::Ack { .. }
            | Message::Error { .. } => None,
        }
    }
}

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 256
}

/// One grant: a device may use the listed scopes in one session until the
/// expiry time. Revocation is explicit and immediate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub device_id: String,
    pub session_id: String,
    pub scopes: Vec<Scope>,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub revoked: bool,
}

impl Grant {
    pub fn has_scope(&self, scope: Scope) -> bool {
        self.scopes.contains(&scope)
    }

    pub fn is_live(&self, now_unix: u64) -> bool {
        !self.revoked && now_unix <= self.expires_at_unix
    }
}

/// Bounded store of session grants, keyed by (device, session).
#[derive(Default)]
pub struct GrantStore {
    grants: Vec<Grant>,
}

impl GrantStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.grants.len()
    }

    pub fn is_empty(&self) -> bool {
        self.grants.is_empty()
    }

    pub fn prune_expired(&mut self, now_unix: u64) {
        self.grants.retain(|g| now_unix <= g.expires_at_unix);
    }

    /// Issue a grant. Scopes are deduplicated; an empty scope list and a
    /// zero TTL are refused. Re-issuing for the same (device, session)
    /// replaces the previous grant.
    pub fn issue(
        &mut self,
        device_id: &str,
        session_id: &str,
        scopes: &[Scope],
        now_unix: u64,
        ttl_secs: u64,
    ) -> Result<(), String> {
        if !valid_id(device_id) || !valid_id(session_id) {
            return Err("grant device and session ids must be 1..256 bytes".into());
        }
        if scopes.is_empty() {
            return Err("grant must carry at least one scope".into());
        }
        if ttl_secs == 0 {
            return Err("grant TTL must be at least 1 second".into());
        }
        self.prune_expired(now_unix);
        let mut unique: Vec<Scope> = Vec::new();
        for scope in scopes {
            if !unique.contains(scope) {
                unique.push(*scope);
            }
        }
        let grant = Grant {
            device_id: device_id.to_string(),
            session_id: session_id.to_string(),
            scopes: unique,
            issued_at_unix: now_unix,
            expires_at_unix: now_unix.saturating_add(ttl_secs),
            revoked: false,
        };
        if let Some(pos) = self
            .grants
            .iter()
            .position(|g| g.device_id == device_id && g.session_id == session_id)
        {
            self.grants[pos] = grant;
        } else {
            if self.grants.len() >= MAX_GRANTS {
                return Err("too many grants".into());
            }
            self.grants.push(grant);
        }
        Ok(())
    }

    /// Revoke one session grant. Returns true if a grant was found.
    pub fn revoke(&mut self, device_id: &str, session_id: &str) -> bool {
        let mut found = false;
        for grant in self.grants.iter_mut() {
            if grant.device_id == device_id && grant.session_id == session_id {
                grant.revoked = true;
                found = true;
            }
        }
        found
    }

    /// Revoke every grant for a device. Returns the number revoked.
    pub fn revoke_device(&mut self, device_id: &str) -> usize {
        let mut count = 0;
        for grant in self.grants.iter_mut() {
            if grant.device_id == device_id && !grant.revoked {
                grant.revoked = true;
                count += 1;
            }
        }
        count
    }

    /// Fail-closed authorization for one decoded envelope from a device
    /// whose identity was established by pairing + pinned TLS. Messages
    /// without a session (`HELLO`, `ACK`, `ERROR`) need no grant; every
    /// message carrying a session id needs a live grant for that session,
    /// and control messages additionally need their scope.
    pub fn authorize(
        &self,
        device_id: &str,
        envelope: &Envelope,
        now_unix: u64,
    ) -> Result<(), String> {
        let session_id = match &envelope.message {
            Message::StartCapture { session_id }
            | Message::StopCapture { session_id }
            | Message::SessionMetadata { session_id, .. }
            | Message::CaptureComplete { session_id, .. }
            | Message::ExportRequest { session_id, .. } => Some(session_id),
            Message::PacketBatch { session_id, .. } => Some(session_id),
            Message::Hello { .. } | Message::Ack { .. } | Message::Error { .. } => None,
        };
        let Some(session_id) = session_id else {
            return Ok(());
        };
        let grant = self
            .grants
            .iter()
            .find(|g| g.device_id == device_id && g.session_id == *session_id)
            .ok_or_else(|| "no grant for this device and session".to_string())?;
        if grant.revoked {
            return Err("grant revoked".into());
        }
        if now_unix > grant.expires_at_unix {
            return Err("grant expired".into());
        }
        if let Some(scope) = Scope::for_message(&envelope.message) {
            if !grant.has_scope(scope) {
                return Err("grant lacks the required scope".into());
            }
        }
        Ok(())
    }
}
