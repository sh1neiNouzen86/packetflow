//! Monotonic batch sequencing: gap detection on receipt and ACK tracking
//! on send. Sequences are per session, start at 0, and increase by one
//! per batch. A receiver reports the exact missing sequences so the sender
//! can retransmit them after reconnect; a sender retransmits only the
//! sequences the ACK tracker reports unacknowledged. Queues are bounded:
//! at most 256 batches may be unacknowledged and at most 1024 sequences
//! of gap may be tracked, after which the session must resynchronize
//! (reconnect and resume from the last acknowledged sequence).

pub const MAX_PENDING_ACK: usize = 256;
pub const MAX_MISSING_TRACKED: usize = 1024;

/// What observing one inbound sequence means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation {
    /// The next sequence in order.
    InOrder,
    /// Already seen; a retransmission or a duplicate delivery.
    Duplicate,
    /// A sequence that was previously reported missing.
    GapFilled,
    /// Ahead of the expected sequence; the gap is recorded as missing.
    OutOfOrderBuffered,
    /// So far ahead the gap cannot be tracked; resynchronize the session.
    TooFarAhead,
}

/// Inbound sequence state for one session.
#[derive(Clone, Debug)]
pub struct InboundSequence {
    expected: u64,
    highest: u64,
    missing: Vec<u64>,
}

impl InboundSequence {
    pub fn new() -> Self {
        Self {
            expected: 0,
            highest: 0,
            missing: Vec::new(),
        }
    }

    /// The next sequence number that would arrive in order.
    pub fn expected(&self) -> u64 {
        self.expected
    }

    pub fn highest_seen(&self) -> u64 {
        self.highest
    }

    /// Missing sequences, ascending, that the sender should retransmit.
    pub fn missing(&self) -> &[u64] {
        &self.missing
    }

    pub fn has_gaps(&self) -> bool {
        !self.missing.is_empty()
    }

    pub fn observe(&mut self, sequence: u64) -> Observation {
        if sequence > self.highest {
            self.highest = sequence;
        }
        if sequence < self.expected {
            if let Some(pos) = self.missing.iter().position(|m| *m == sequence) {
                self.missing.remove(pos);
                Observation::GapFilled
            } else {
                Observation::Duplicate
            }
        } else if sequence == self.expected {
            let gap_filled = if let Some(pos) = self.missing.iter().position(|m| *m == sequence) {
                self.missing.remove(pos);
                true
            } else {
                false
            };
            self.expected += 1;
            while let Some(pos) = self.missing.iter().position(|m| *m == self.expected) {
                self.missing.remove(pos);
                self.expected += 1;
            }
            if gap_filled {
                Observation::GapFilled
            } else {
                Observation::InOrder
            }
        } else if sequence - self.expected > MAX_MISSING_TRACKED as u64 {
            Observation::TooFarAhead
        } else {
            let mut next = self.expected;
            while next < sequence {
                if !self.missing.contains(&next) {
                    self.missing.push(next);
                }
                next += 1;
            }
            Observation::OutOfOrderBuffered
        }
    }
}

impl Default for InboundSequence {
    fn default() -> Self {
        Self::new()
    }
}

/// One sent batch awaiting its ACK.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingBatch {
    pub sequence: u64,
    pub sent_at_ms: u64,
    pub payload_len: usize,
}

/// Outbound ACK tracking for one session. This tracks which sequences are
/// unacknowledged; the caller retains the batch payloads (bounded by
/// `MAX_PENDING_ACK`) and retransmits the sequences this tracker reports.
#[derive(Clone, Debug, Default)]
pub struct AckTracker {
    next_sequence: u64,
    pending: Vec<PendingBatch>,
}

impl AckTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn next_sequence(&self) -> u64 {
        self.next_sequence
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn pending(&self) -> &[PendingBatch] {
        &self.pending
    }

    /// Assign the next sequence to a batch just sent. Fails when 256
    /// batches are already unacknowledged: the sender must wait for ACKs
    /// (or a reconnect resynchronization) instead of growing the queue.
    pub fn record_sent(&mut self, sent_at_ms: u64, payload_len: usize) -> Result<u64, String> {
        if self.pending.len() >= MAX_PENDING_ACK {
            return Err("too many unacknowledged batches".into());
        }
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        self.pending.push(PendingBatch {
            sequence,
            sent_at_ms,
            payload_len,
        });
        Ok(sequence)
    }

    /// Mark one sequence acknowledged. Returns true if it was pending.
    pub fn acknowledge(&mut self, sequence: u64) -> bool {
        match self.pending.iter().position(|p| p.sequence == sequence) {
            Some(pos) => {
                self.pending.remove(pos);
                true
            }
            None => false,
        }
    }

    /// Sequences unacknowledged for longer than `timeout_ms` at `now_ms`.
    /// The caller retransmits these (oldest first) or, after reconnect,
    /// resumes from the smallest.
    pub fn unacked_older_than(&self, now_ms: u64, timeout_ms: u64) -> Vec<u64> {
        let mut out = Vec::new();
        for batch in self.pending.iter() {
            if now_ms.saturating_sub(batch.sent_at_ms) > timeout_ms {
                out.push(batch.sequence);
            }
        }
        out
    }

    /// Drop all pending state after a reconnect; the session resumes from
    /// the last sequence the peer acknowledged, supplied by the caller.
    pub fn resynchronize(&mut self, resume_from_sequence: u64) {
        self.pending.clear();
        self.next_sequence = resume_from_sequence;
    }
}
