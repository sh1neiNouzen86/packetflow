//! Bounded limits for managed TShark and dumpcap subprocesses.
//!
//! Every limit here is a hard cap, not a hint. A tool that exceeds a
//! limit fails closed instead of growing memory, output, or runtime
//! without bound. Callers may tighten a limit through the option types;
//! they may not raise one above the constant for that limit.

/// Longest display or capture filter accepted, in bytes.
pub const MAX_FILTER_LEN: usize = 4096;
/// Longest single tshark field name accepted, in bytes.
pub const MAX_FIELD_NAME_LEN: usize = 128;
/// Most tshark fields requested in one dissection.
pub const MAX_FIELDS: usize = 64;
/// Most bytes kept per child stream (stdout or stderr).
pub const MAX_OUTPUT_BYTES: usize = 16 * 1024 * 1024;
/// Most bytes kept from a version probe or interface listing.
pub const MAX_SMALL_OUTPUT_BYTES: usize = 1024 * 1024;
/// Largest capture file accepted as tshark input, in bytes.
pub const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;
/// Most packets returned by one dissection.
pub const MAX_PACKETS: usize = 100_000;
/// Largest dumpcap output file accepted, in bytes.
pub const MAX_CAPTURE_FILE_BYTES: u64 = 256 * 1024 * 1024;
/// Longest interface name accepted, in bytes.
pub const MAX_INTERFACE_NAME_LEN: usize = 128;
/// Longest executable version line accepted, in bytes.
pub const MAX_VERSION_BYTES: usize = 8192;
/// Default per-run timeout, in seconds.
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;
/// Longest per-run timeout a caller may request, in seconds.
pub const MAX_TIMEOUT_SECS: u64 = 300;
/// Timeout for a version probe or interface listing, in seconds.
pub const PROBE_TIMEOUT_SECS: u64 = 10;
/// Grace added to a dumpcap duration capture, in seconds.
pub const CAPTURE_GRACE_SECS: u64 = 15;
/// Largest snap length accepted for dumpcap, in bytes.
pub const MAX_SNAPLEN: u32 = 262_144;
/// Most stderr text kept inside a non-zero-exit error, in bytes.
pub const MAX_ERROR_TEXT_BYTES: usize = 2048;
