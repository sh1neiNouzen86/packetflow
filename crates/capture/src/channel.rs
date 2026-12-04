//! Admission and drain sides of a capture channel.
//!
//! `submit` is the only producer entry point. It copies the raw bytes
//! under a short mutex lock, then makes exactly one `try_send` attempt
//! (plus one for a pending gap, ahead of the packet, so gaps stay in
//! order). It never waits on the drain and never parses; the only
//! synchronisation is that short lock, held while copying and checking
//! limits.
//! A pending gap blocks later admissions until it is delivered:
//! admitting a later packet first would put the stream out of order
//! and hide the loss, so the later packet is dropped instead and
//! merges into the same gap.

use crate::stats::lock_shared;
use crate::stats::Shared;
use crate::AdmissionError;
use crate::CaptureItem;
use crate::CaptureLimits;
use crate::DropReason;
use crate::RawPacket;
use crate::SubmitOutcome;
use std::sync::mpsc;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

/// Producer side of a capture channel. Cheap to clone: clones share
/// the same channel, sequence counter, and counters, so several
/// forwarding threads can submit through clones safely.
pub struct CaptureAdmission {
    shared: Arc<Mutex<Shared>>,
    limits: CaptureLimits,
}

impl Clone for CaptureAdmission {
    fn clone(&self) -> Self {
        lock_shared(&self.shared).producers += 1;
        Self {
            shared: Arc::clone(&self.shared),
            limits: self.limits,
        }
    }
}

impl CaptureAdmission {
    pub fn limits(&self) -> CaptureLimits {
        self.limits
    }

    /// Offer one raw packet for recording. Copies `data` under a short
    /// lock, then tries a single nonblocking send. Returns
    /// `Admitted(sequence)` on success, or `Dropped(reason)` with the
    /// loss counted.
    pub fn submit(&self, timestamp_ns: u64, data: &[u8]) -> SubmitOutcome {
        let mut inner = lock_shared(&self.shared);
        if inner.closed || inner.sender.is_none() {
            inner.record_closed(data.len() as u64);
            return SubmitOutcome::Dropped(DropReason::Closed);
        }
        if data.len() > self.limits.max_packet_bytes {
            let sequence = inner.take_sequence();
            inner.record_loss(sequence, data.len() as u64, DropReason::Oversize);
            return SubmitOutcome::Dropped(DropReason::Oversize);
        }
        if inner.queued_bytes.saturating_add(data.len()) > self.limits.max_bytes {
            let sequence = inner.take_sequence();
            inner.record_loss(sequence, data.len() as u64, DropReason::ByteBudget);
            return SubmitOutcome::Dropped(DropReason::ByteBudget);
        }
        if let Some(gap) = inner.pending_gap.take() {
            let sender = inner.sender.clone().expect("sender present");
            match sender.try_send(CaptureItem::Gap(gap)) {
                Ok(()) => {
                    inner.gaps_emitted += 1;
                    inner.gap_packets_emitted += gap.packets;
                    inner.gap_bytes_emitted += gap.bytes;
                }
                Err(mpsc::TrySendError::Full(_)) => {
                    inner.pending_gap = Some(gap);
                    let sequence = inner.take_sequence();
                    inner.record_loss(sequence, data.len() as u64, DropReason::Full);
                    return SubmitOutcome::Dropped(DropReason::Full);
                }
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    inner.pending_gap = Some(gap);
                    inner.closed = true;
                    inner.sender = None;
                    inner.record_closed(data.len() as u64);
                    return SubmitOutcome::Dropped(DropReason::Closed);
                }
            }
        }
        let sequence = inner.take_sequence();
        let packet = RawPacket {
            sequence,
            timestamp_ns,
            data: data.to_vec(),
        };
        let len = packet.data.len();
        let sender = inner.sender.clone().expect("sender present");
        match sender.try_send(CaptureItem::Packet(packet)) {
            Ok(()) => {
                inner.queued_packets += 1;
                inner.queued_bytes = inner.queued_bytes.saturating_add(len);
                inner.admitted_packets += 1;
                inner.admitted_bytes += len as u64;
                SubmitOutcome::Admitted(sequence)
            }
            Err(mpsc::TrySendError::Full(_)) => {
                inner.record_loss(sequence, len as u64, DropReason::Full);
                SubmitOutcome::Dropped(DropReason::Full)
            }
            Err(mpsc::TrySendError::Disconnected(_)) => {
                inner.next_sequence = sequence;
                inner.closed = true;
                inner.sender = None;
                inner.record_closed(len as u64);
                SubmitOutcome::Dropped(DropReason::Closed)
            }
        }
    }

    /// End the stream. Idempotent. Queued items stay drainable; the
    /// pending gap, if any, stays visible in `stats()` and is not
    /// erased. Dropping the last admission clone closes it the same
    /// way; dropping a clone while others remain does not close it.
    pub fn close(&self) {
        let mut inner = lock_shared(&self.shared);
        inner.closed = true;
        inner.sender = None;
    }

    pub fn is_closed(&self) -> bool {
        lock_shared(&self.shared).closed
    }

    pub fn stats(&self) -> crate::CaptureStats {
        lock_shared(&self.shared).snapshot()
    }
}

impl Drop for CaptureAdmission {
    fn drop(&mut self) {
        let mut inner = lock_shared(&self.shared);
        inner.producers = inner.producers.saturating_sub(1);
        if inner.producers == 0 {
            inner.closed = true;
            inner.sender = None;
        }
    }
}

/// Consumer side of a capture channel. The principal drains items
/// here and persists them; this crate writes nothing to disk.
/// Dropping the drain disconnects the channel: the next submit
/// returns `Closed` and the admission marks itself closed.
pub struct CaptureDrain {
    receiver: mpsc::Receiver<CaptureItem>,
    shared: Arc<Mutex<Shared>>,
}

impl CaptureDrain {
    fn note_received(&self, item: &CaptureItem) {
        if let CaptureItem::Packet(packet) = item {
            let mut inner = lock_shared(&self.shared);
            inner.queued_packets = inner.queued_packets.saturating_sub(1);
            inner.queued_bytes = inner.queued_bytes.saturating_sub(packet.data.len());
        }
    }

    /// Nonblocking receive. `None` when the queue is empty, or when
    /// the admission closed and the queue is drained.
    pub fn try_recv(&self) -> Option<CaptureItem> {
        match self.receiver.try_recv() {
            Ok(item) => {
                self.note_received(&item);
                Some(item)
            }
            Err(_) => None,
        }
    }

    /// Blocking receive. `None` only when the admission closed and
    /// the queue is drained.
    pub fn recv(&self) -> Option<CaptureItem> {
        match self.receiver.recv() {
            Ok(item) => {
                self.note_received(&item);
                Some(item)
            }
            Err(_) => None,
        }
    }

    /// Blocking receive with a timeout. `None` on timeout, or when
    /// the admission closed and the queue is drained.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<CaptureItem> {
        match self.receiver.recv_timeout(timeout) {
            Ok(item) => {
                self.note_received(&item);
                Some(item)
            }
            Err(_) => None,
        }
    }

    /// Collect every item currently queued, in order, without blocking.
    pub fn drain_available(&self) -> Vec<CaptureItem> {
        let mut items = Vec::new();
        while let Some(item) = self.try_recv() {
            items.push(item);
        }
        items
    }

    pub fn is_closed(&self) -> bool {
        lock_shared(&self.shared).closed
    }

    pub fn stats(&self) -> crate::CaptureStats {
        lock_shared(&self.shared).snapshot()
    }
}

/// Create a bounded capture channel. Fails only on invalid limits.
/// `max_packets` is the `sync_channel` bound; 0 is rendezvous.
pub fn capture_channel(
    limits: CaptureLimits,
) -> Result<(CaptureAdmission, CaptureDrain), AdmissionError> {
    limits.validate()?;
    let (sender, receiver) = mpsc::sync_channel(limits.max_packets);
    let shared = Arc::new(Mutex::new(Shared::new(sender)));
    Ok((
        CaptureAdmission {
            shared: Arc::clone(&shared),
            limits,
        },
        CaptureDrain { receiver, shared },
    ))
}
