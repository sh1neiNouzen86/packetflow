//! Bounded versioned binary framing for the live stream.
//!
//! Wire format, big-endian, no recursion, loop-based decode:
//!
//! ```text
//! offset  0  1  2  3  4  5  6  7  8  9 10  payload...
//!         magic 'P' 'F' '0' '1' | version u16 | kind u8 | length u32
//! ```
//!
//! `Control` frames carry one JSON `Envelope` (see `lib.rs`); `Batch`
//! frames carry raw binary packet bytes described by a preceding
//! `PacketBatch` control descriptor. Payloads are capped at 1 MiB so a
//! hostile or buggy peer cannot force unbounded allocation. This framing
//! is transport-agnostic: it runs over the pinned TLS 1.3 channel (or, for
//! offline testing only, over a local loopback the caller must never
//! describe as secure).

use crate::Envelope;

pub const FRAME_MAGIC: [u8; 4] = *b"PF01";
pub const FRAME_HEADER_LEN: usize = 11;
pub const MAX_FRAME_PAYLOAD_BYTES: usize = 1_048_576;
/// Decoder buffer cap: one complete max-size frame plus one header.
pub const MAX_BUFFERED_BYTES: usize = MAX_FRAME_PAYLOAD_BYTES + 2 * FRAME_HEADER_LEN;

/// Frame payload kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameKind {
    Control = 1,
    Batch = 2,
}

impl FrameKind {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Control),
            2 => Some(Self::Batch),
            _ => None,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

/// One decoded frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub kind: FrameKind,
    pub payload: Vec<u8>,
}

/// Encode one frame. Refuses payloads over 1 MiB.
pub fn encode_frame(kind: FrameKind, payload: &[u8]) -> Result<Vec<u8>, String> {
    if payload.len() > MAX_FRAME_PAYLOAD_BYTES {
        return Err("frame payload exceeds 1 MiB".into());
    }
    let mut out = Vec::with_capacity(FRAME_HEADER_LEN + payload.len());
    out.extend_from_slice(&FRAME_MAGIC);
    out.extend_from_slice(&crate::VERSION.to_be_bytes());
    out.push(kind.as_u8());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Encode a JSON control envelope as a `Control` frame.
pub fn encode_control(envelope: &Envelope) -> Result<Vec<u8>, String> {
    encode_frame(FrameKind::Control, &envelope.encode()?)
}

/// Decode a `Control` frame back into an envelope. Wrong kind is an error.
pub fn decode_control(frame: &Frame) -> Result<Envelope, String> {
    if frame.kind != FrameKind::Control {
        return Err("expected a control frame".into());
    }
    Envelope::decode(&frame.payload)
}

/// Try to decode one frame from the front of `bytes`.
/// Returns `Ok(None)` when more bytes are needed, `Ok(Some((frame, used)))`
/// on success, and `Err` on any malformed or oversized header. Never
/// allocates more than the declared payload length.
pub fn decode_one(bytes: &[u8]) -> Result<Option<(Frame, usize)>, String> {
    if bytes.len() < FRAME_HEADER_LEN {
        return Ok(None);
    }
    if bytes[0..4] != FRAME_MAGIC {
        return Err("bad frame magic".into());
    }
    let version = u16::from_be_bytes([bytes[4], bytes[5]]);
    if version != crate::VERSION {
        return Err("unsupported frame version".into());
    }
    let kind = FrameKind::from_u8(bytes[6]).ok_or_else(|| "unknown frame kind".to_string())?;
    let length = u32::from_be_bytes([bytes[7], bytes[8], bytes[9], bytes[10]]) as usize;
    if length > MAX_FRAME_PAYLOAD_BYTES {
        return Err("frame payload exceeds 1 MiB".into());
    }
    if bytes.len() < FRAME_HEADER_LEN + length {
        return Ok(None);
    }
    Ok(Some((
        Frame {
            kind,
            payload: bytes[FRAME_HEADER_LEN..FRAME_HEADER_LEN + length].to_vec(),
        },
        FRAME_HEADER_LEN + length,
    )))
}

/// Incremental frame decoder for a byte stream. Feed arbitrary chunks;
/// completed frames are returned in order. The internal buffer is capped
/// so a peer that never completes a frame cannot grow memory without
/// bound. Any malformed byte fails the whole stream: callers must drop
/// the connection and reconnect (see `backoff`).
#[derive(Default)]
pub struct FrameDecoder {
    buffer: Vec<u8>,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }

    pub fn feed(&mut self, chunk: &[u8]) -> Result<Vec<Frame>, String> {
        if self.buffer.len() + chunk.len() > MAX_BUFFERED_BYTES {
            return Err("frame decoder buffer exceeded".into());
        }
        self.buffer.extend_from_slice(chunk);
        let mut frames = Vec::new();
        while let Some((frame, used)) = decode_one(&self.buffer)? {
            self.buffer.drain(..used);
            frames.push(frame);
        }
        Ok(frames)
    }
}
