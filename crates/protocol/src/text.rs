//! Small byte/text helpers. No cryptography: hex encoding and
//! constant-time comparison of already-computed digests only. Hashing and
//! randomness come from vetted crates supplied by the caller.

/// Lowercase hex encoding of arbitrary bytes.
pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    let mut i = 0;
    while i < bytes.len() {
        out.push(HEX[(bytes[i] >> 4) as usize] as char);
        out.push(HEX[(bytes[i] & 0x0f) as usize] as char);
        i += 1;
    }
    out
}

fn nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parse a 64-character hex digest into 32 bytes.
pub fn hex_decode_32(s: &str) -> Option<[u8; 32]> {
    let bytes = s.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        out[i] = (nibble(bytes[i * 2])? << 4) | nibble(bytes[i * 2 + 1])?;
        i += 1;
    }
    Some(out)
}

/// Constant-time equality for 32-byte digests. Use for secret hashes and
/// certificate fingerprints, never plain `==` on secret material.
pub fn constant_time_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    let mut i = 0;
    while i < 32 {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    diff == 0
}
