//! Shared counters and gap state for one capture channel.
//!
//! Counters are monotonic and never reset. They live in shared state
//! reachable from both the admission and the drain, so a loss record
//! survives `close` and survives dropping either side. A pending gap
//! is the loss the stream has not yet carried; it is merged as drops
//! accumulate and flushed into the stream ahead of the next admitted
//! packet. Closed drops take no sequence and never enter a gap,
//! because the stream has ended and no gap for them could be delivered.

use crate::DropReason;
use crate::GapRecord;
use std::sync::mpsc;
use std::sync::Mutex;
use std::sync::MutexGuard;

/// Monotonic counters snapshot. Counts only grow, except the queued
/// counts, which fall as the drain receives packets. `pending_gap`
/// is the loss the stream has not yet carried; `None` means no
/// undelivered loss exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureStats {
    pub admitted_packets: u64,
    pub admitted_bytes: u64,
    pub dropped_packets: u64,
    pub dropped_bytes: u64,
    pub dropped_oversize_packets: u64,
    pub dropped_oversize_bytes: u64,
    pub dropped_full_packets: u64,
    pub dropped_full_bytes: u64,
    pub dropped_byte_budget_packets: u64,
    pub dropped_byte_budget_bytes: u64,
    pub dropped_closed_packets: u64,
    pub dropped_closed_bytes: u64,
    pub gaps_emitted: u64,
    pub gap_packets_emitted: u64,
    pub gap_bytes_emitted: u64,
    pub queued_packets: usize,
    pub queued_bytes: usize,
    pub next_sequence: u64,
    pub pending_gap: Option<GapRecord>,
    pub closed: bool,
}

pub(crate) struct Shared {
    pub(crate) sender: Option<mpsc::SyncSender<crate::CaptureItem>>,
    pub(crate) closed: bool,
    pub(crate) producers: usize,
    pub(crate) next_sequence: u64,
    pub(crate) queued_packets: usize,
    pub(crate) queued_bytes: usize,
    pub(crate) pending_gap: Option<GapRecord>,
    pub(crate) admitted_packets: u64,
    pub(crate) admitted_bytes: u64,
    pub(crate) dropped_packets: u64,
    pub(crate) dropped_bytes: u64,
    pub(crate) dropped_oversize_packets: u64,
    pub(crate) dropped_oversize_bytes: u64,
    pub(crate) dropped_full_packets: u64,
    pub(crate) dropped_full_bytes: u64,
    pub(crate) dropped_byte_budget_packets: u64,
    pub(crate) dropped_byte_budget_bytes: u64,
    pub(crate) dropped_closed_packets: u64,
    pub(crate) dropped_closed_bytes: u64,
    pub(crate) gaps_emitted: u64,
    pub(crate) gap_packets_emitted: u64,
    pub(crate) gap_bytes_emitted: u64,
}

impl Shared {
    pub(crate) fn new(sender: mpsc::SyncSender<crate::CaptureItem>) -> Self {
        Self {
            sender: Some(sender),
            closed: false,
            producers: 1,
            next_sequence: 0,
            queued_packets: 0,
            queued_bytes: 0,
            pending_gap: None,
            admitted_packets: 0,
            admitted_bytes: 0,
            dropped_packets: 0,
            dropped_bytes: 0,
            dropped_oversize_packets: 0,
            dropped_oversize_bytes: 0,
            dropped_full_packets: 0,
            dropped_full_bytes: 0,
            dropped_byte_budget_packets: 0,
            dropped_byte_budget_bytes: 0,
            dropped_closed_packets: 0,
            dropped_closed_bytes: 0,
            gaps_emitted: 0,
            gap_packets_emitted: 0,
            gap_bytes_emitted: 0,
        }
    }

    pub(crate) fn take_sequence(&mut self) -> u64 {
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        sequence
    }

    pub(crate) fn record_loss(&mut self, sequence: u64, bytes: u64, reason: DropReason) {
        self.dropped_packets += 1;
        self.dropped_bytes += bytes;
        match reason {
            DropReason::Oversize => {
                self.dropped_oversize_packets += 1;
                self.dropped_oversize_bytes += bytes;
            }
            DropReason::Full => {
                self.dropped_full_packets += 1;
                self.dropped_full_bytes += bytes;
            }
            DropReason::ByteBudget => {
                self.dropped_byte_budget_packets += 1;
                self.dropped_byte_budget_bytes += bytes;
            }
            DropReason::Closed => return,
        }
        match &mut self.pending_gap {
            Some(gap) => gap.merge(sequence, bytes),
            None => self.pending_gap = Some(GapRecord::single(sequence, bytes)),
        }
    }

    pub(crate) fn record_closed(&mut self, bytes: u64) {
        self.dropped_packets += 1;
        self.dropped_bytes += bytes;
        self.dropped_closed_packets += 1;
        self.dropped_closed_bytes += bytes;
    }

    pub(crate) fn snapshot(&self) -> CaptureStats {
        CaptureStats {
            admitted_packets: self.admitted_packets,
            admitted_bytes: self.admitted_bytes,
            dropped_packets: self.dropped_packets,
            dropped_bytes: self.dropped_bytes,
            dropped_oversize_packets: self.dropped_oversize_packets,
            dropped_oversize_bytes: self.dropped_oversize_bytes,
            dropped_full_packets: self.dropped_full_packets,
            dropped_full_bytes: self.dropped_full_bytes,
            dropped_byte_budget_packets: self.dropped_byte_budget_packets,
            dropped_byte_budget_bytes: self.dropped_byte_budget_bytes,
            dropped_closed_packets: self.dropped_closed_packets,
            dropped_closed_bytes: self.dropped_closed_bytes,
            gaps_emitted: self.gaps_emitted,
            gap_packets_emitted: self.gap_packets_emitted,
            gap_bytes_emitted: self.gap_bytes_emitted,
            queued_packets: self.queued_packets,
            queued_bytes: self.queued_bytes,
            next_sequence: self.next_sequence,
            pending_gap: self.pending_gap,
            closed: self.closed,
        }
    }
}

pub(crate) fn lock_shared(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    match shared.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}
