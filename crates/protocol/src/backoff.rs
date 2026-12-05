//! Capped exponential reconnect backoff with deterministic jitter.
//!
//! Delays start at 250 ms, double per attempt, and never exceed 30 s.
//! After 8 failed attempts the caller must stop retrying on its own and
//! surface the failure instead of looping forever. Jitter comes from a
//! small xorshift seeded by the caller (for example from a session id);
//! it only spreads simultaneous reconnects, it is not randomness for any
//! security purpose.

pub const DEFAULT_BASE_MS: u64 = 250;
pub const DEFAULT_CAP_MS: u64 = 30_000;
pub const DEFAULT_MAX_ATTEMPTS: u32 = 8;

/// Reconnect backoff state for one session.
#[derive(Clone, Debug)]
pub struct Backoff {
    base_ms: u64,
    cap_ms: u64,
    max_attempts: u32,
    attempts: u32,
    state: u64,
}

impl Backoff {
    pub fn new() -> Self {
        Self::with_seed(0x9e37_79b9_7f4a_7c15)
    }

    pub fn with_seed(seed: u64) -> Self {
        Self {
            base_ms: DEFAULT_BASE_MS,
            cap_ms: DEFAULT_CAP_MS,
            max_attempts: DEFAULT_MAX_ATTEMPTS,
            attempts: 0,
            state: if seed == 0 {
                0x9e37_79b9_7f4a_7c15
            } else {
                seed
            },
        }
    }

    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    pub fn exhausted(&self) -> bool {
        self.attempts >= self.max_attempts
    }

    pub fn reset(&mut self) {
        self.attempts = 0;
    }

    fn next_jitter(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state % bound
    }

    /// Delay before the next reconnect attempt, in milliseconds, or `None`
    /// when the attempt budget is exhausted. The caller sleeps this long,
    /// attempts one reconnect, and calls this again on failure; on success
    /// it calls `reset`.
    pub fn next_delay_ms(&mut self) -> Option<u64> {
        if self.attempts >= self.max_attempts {
            return None;
        }
        let shift = self.attempts.min(10);
        let exponential = self.base_ms.saturating_mul(1u64 << shift).min(self.cap_ms);
        let jitter = self.next_jitter(exponential / 4 + 1);
        self.attempts += 1;
        Some(exponential.saturating_add(jitter).min(self.cap_ms))
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}
