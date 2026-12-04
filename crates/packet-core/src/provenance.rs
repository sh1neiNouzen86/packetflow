//! Provenance: where a packet summary came from, stated honestly.
//!
//! A summary from a physical interface, a virtual interface (for example
//! a packet-tunnel / utun interface on Feed), a reconstructed packet
//! (for example reassembled from fragments, or rebuilt from an imported
//! file), and an imported capture are different kinds of evidence. They
//! must not be presented as the same thing.
//!
//! - `Captured`: bytes as delivered by a named interface, in order.
//! - `VirtualInterface`: bytes delivered by a virtual / tunnel interface.
//!   The interface name (e.g. `utun2`) is recorded when known; the packet
//!   was not seen on a physical wire.
//! - `Reconstructed`: the summary was derived from more than one original
//!   packet, or from bytes that were rebuilt rather than captured verbatim.
//!   `detail` must say how (e.g. `IPv4 fragment reassembly`, or
//!   `rebuilt from PCAPNG import`). Reconstructed data is not original
//!   wire bytes.
//! - `Imported`: read back from a stored capture file. Original bytes are
//!   preserved by the storage layer, but this summary was not captured
//!   live in this session.
//! - `Unknown`: provenance was not recorded. Do not guess a source.

use serde::{Deserialize, Serialize};

/// How a packet summary was obtained.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum ProvenanceKind {
    Captured,
    VirtualInterface,
    Reconstructed,
    Imported,
    Unknown,
}

/// Provenance for one packet summary.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub kind: ProvenanceKind,
    pub interface_name: Option<String>,
    pub interface_id: Option<u32>,
    pub detail: Option<String>,
    /// True when a capture gap is known to precede this packet.
    pub has_gap_before: bool,
}

impl Provenance {
    pub fn captured() -> Self {
        Self {
            kind: ProvenanceKind::Captured,
            interface_name: None,
            interface_id: None,
            detail: None,
            has_gap_before: false,
        }
    }
    pub fn virtual_interface(name: impl Into<String>) -> Self {
        Self {
            kind: ProvenanceKind::VirtualInterface,
            interface_name: Some(name.into()),
            interface_id: None,
            detail: None,
            has_gap_before: false,
        }
    }
    pub fn reconstructed(detail: impl Into<String>) -> Self {
        Self {
            kind: ProvenanceKind::Reconstructed,
            interface_name: None,
            interface_id: None,
            detail: Some(detail.into()),
            has_gap_before: false,
        }
    }
    pub fn imported(detail: impl Into<String>) -> Self {
        Self {
            kind: ProvenanceKind::Imported,
            interface_name: None,
            interface_id: None,
            detail: Some(detail.into()),
            has_gap_before: false,
        }
    }
    pub fn unknown() -> Self {
        Self {
            kind: ProvenanceKind::Unknown,
            interface_name: None,
            interface_id: None,
            detail: None,
            has_gap_before: false,
        }
    }
    pub fn with_interface_id(mut self, id: u32) -> Self {
        self.interface_id = Some(id);
        self
    }
    pub fn with_gap_before(mut self) -> Self {
        self.has_gap_before = true;
        self
    }
    pub fn is_original_capture(&self) -> bool {
        matches!(
            self.kind,
            ProvenanceKind::Captured | ProvenanceKind::VirtualInterface
        )
    }
}
