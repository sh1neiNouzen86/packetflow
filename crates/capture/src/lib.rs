//! PacketFlow capture: bounded, nonblocking recording admission.
//!
//! Forwarding copies raw packet bytes here before parsing. This crate
//! never parses: `submit` takes `&[u8]`, copies it into an owned
//! `RawPacket`, and offers the copy to the drain. No parser is called,
//! and this crate does not depend on `packet-core`.
//!
//! # Lifecycle
//! 1. `capture_channel(limits)` returns `(CaptureAdmission, CaptureDrain)`.
//! 2. Producers call `CaptureAdmission::submit`, which never waits on
//!    the drain: it uses `SyncSender::try_send` only, under a short
//!    mutex lock held while copying and checking limits. A slow
//!    recorder or mirror can never stall forwarding; excess packets
//!    are dropped and counted.
//! 3. The principal drains with `CaptureDrain::try_recv`, `recv`,
//!    `recv_timeout`, or `drain_available` and persists packets itself.
//!    There is no disk writer in this crate yet.
//! 4. `CaptureAdmission::close` (or dropping the admission) ends the
//!    stream. Queued items stay drainable; after the queue empties the
//!    drain returns `None`.
//!
//! # Limits
//! `CaptureLimits` bounds the queue in packets (`max_packets`, the
//! `sync_channel` bound; 0 is a rendezvous channel), in queued bytes
//! (`max_bytes`), and per packet (`max_packet_bytes`, a snap length).
//! A packet larger than `max_packet_bytes` is dropped as oversize, a
//! packet that would push queued bytes past `max_bytes` is dropped as
//! over budget, and a packet offered to a full queue is dropped as full.
//! Each reason has its own counters, so overload is visible, not silent.
//!
//! # Gaps
//! Every submission, admitted or dropped, advances a monotonic sequence
//! number owned by the admission. Dropped sequences are merged into a
//! pending `GapRecord` (`first_sequence..=last_sequence`, packet and
//! byte counts). The pending gap is flushed into the stream ahead of
//! the next admitted packet, so drained items cover every sequence
//! exactly once, in order, with no silent hole. If the queue is full
//! the gap cannot be flushed; it stays pending, later drops merge into
//! it, and later admissions are dropped (not admitted out of order)
//! until the gap is delivered. The gap also lives in shared state
//! readable through `CaptureStats` on either side, so it survives
//! `close` and survives dropping the admission: closing never erases
//! a loss record. Read `stats().pending_gap` after draining to see
//! any loss the stream could not carry.
//!
//! # Counters lifecycle
//! Counters are monotonic and never reset. `stats()` snapshots them at
//! any time, from either side, before or after close. Admitted counts
//! grow on admission; dropped counts grow per reason on drop; queued
//! counts fall as the drain receives packets. `next_sequence` is the
//! sequence the next submission will take.
//!
//! # Close and error behaviour
//! `close` is idempotent. After close, `submit` returns
//! `SubmitOutcome::Dropped(DropReason::Closed)` and counts the packet
//! under `dropped_closed_*` without advancing the sequence, because
//! the stream has ended and no gap for it could be delivered.
//! Dropping the drain disconnects the channel; the next `submit`
//! observes it, marks the admission closed, counts the packet as
//! closed, and returns `Closed`. Dropping the last admission clone
//! closes the channel the same way `close` does. `capture_channel`
//! fails only on
//! invalid limits (`max_packet_bytes == 0`).

use std::fmt;

/// Bounds for one capture admission channel. All three limits apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureLimits {
    /// Maximum queued items (packets plus gap records) in the channel.
    /// This is the `sync_channel` bound. 0 means rendezvous: a submit
    /// succeeds only while a receiver is already waiting in `recv`.
    pub max_packets: usize,
    /// Maximum total bytes of packets currently queued, not yet drained.
    /// Gap records carry no queued bytes.
    pub max_bytes: usize,
    /// Maximum bytes of a single packet (snap length; default 65575
    /// covers a maximum-size IPv6 packet). Larger packets are dropped
    /// as oversize before any copy is made.
    pub max_packet_bytes: usize,
}

impl Default for CaptureLimits {
    fn default() -> Self {
        Self {
            max_packets: 1024,
            max_bytes: 16 * 1024 * 1024,
            max_packet_bytes: 65575,
        }
    }
}

impl CaptureLimits {
    pub fn new(max_packets: usize, max_bytes: usize, max_packet_bytes: usize) -> Self {
        Self {
            max_packets,
            max_bytes,
            max_packet_bytes,
        }
    }

    pub fn validate(&self) -> Result<(), AdmissionError> {
        if self.max_packet_bytes == 0 {
            return Err(AdmissionError::InvalidLimits(String::from(
                "max_packet_bytes must be greater than 0",
            )));
        }
        Ok(())
    }
}

/// Error from `capture_channel`. Only invalid limits can fail creation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdmissionError {
    InvalidLimits(String),
}

impl fmt::Display for AdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AdmissionError::InvalidLimits(msg) => {
                write!(f, "invalid capture limits: {msg}")
            }
        }
    }
}

impl std::error::Error for AdmissionError {}

/// One raw packet, copied at admission time. `data` is opaque bytes;
/// this crate never inspects or parses them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawPacket {
    /// Monotonic sequence assigned by the admission, starting at 0.
    pub sequence: u64,
    /// Capture timestamp in nanoseconds, supplied by the producer.
    pub timestamp_ns: u64,
    /// Copy of the raw packet bytes.
    pub data: Vec<u8>,
}

/// A contiguous run of dropped sequences. Invariant: `packets` equals
/// `last_sequence - first_sequence + 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GapRecord {
    pub first_sequence: u64,
    pub last_sequence: u64,
    pub packets: u64,
    pub bytes: u64,
}

impl GapRecord {
    fn single(sequence: u64, bytes: u64) -> Self {
        Self {
            first_sequence: sequence,
            last_sequence: sequence,
            packets: 1,
            bytes,
        }
    }

    fn merge(&mut self, sequence: u64, bytes: u64) {
        debug_assert_eq!(sequence, self.last_sequence + 1);
        self.last_sequence = sequence;
        self.packets += 1;
        self.bytes += bytes;
    }
}

/// One item delivered to the drain: a packet, or a gap marker for
/// sequences dropped before it. Gaps arrive in sequence order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureItem {
    Packet(RawPacket),
    Gap(GapRecord),
}

impl CaptureItem {
    /// Sequence of the packet, or first sequence of the gap.
    pub fn sequence(&self) -> u64 {
        match self {
            CaptureItem::Packet(packet) => packet.sequence,
            CaptureItem::Gap(gap) => gap.first_sequence,
        }
    }

    pub fn is_gap(&self) -> bool {
        matches!(self, CaptureItem::Gap(_))
    }
}

/// Why a submission was dropped. Each reason has its own counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropReason {
    /// Queue was full (or a pending gap could not be flushed first).
    Full,
    /// Packet exceeded `max_packet_bytes`.
    Oversize,
    /// Packet would push queued bytes past `max_bytes`.
    ByteBudget,
    /// Admission is closed, or the drain was dropped.
    Closed,
}

impl fmt::Display for DropReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            DropReason::Full => "capture queue full",
            DropReason::Oversize => "packet exceeds max_packet_bytes",
            DropReason::ByteBudget => "packet exceeds queued byte budget",
            DropReason::Closed => "capture admission closed",
        };
        write!(f, "{text}")
    }
}

/// Outcome of one `submit`. Never waits on the drain, never panics
/// on overload: overload is reported as `Dropped`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmitOutcome {
    Admitted(u64),
    Dropped(DropReason),
}

impl SubmitOutcome {
    pub fn sequence(&self) -> Option<u64> {
        match self {
            SubmitOutcome::Admitted(sequence) => Some(*sequence),
            SubmitOutcome::Dropped(_) => None,
        }
    }
}

mod channel;
mod stats;
#[cfg(test)]
mod tests;

pub use channel::{capture_channel, CaptureAdmission, CaptureDrain};
pub use stats::CaptureStats;
