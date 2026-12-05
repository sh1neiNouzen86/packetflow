//! PacketFlow dissector: managed TShark and dumpcap integration (M5).
//!
//! The crate runs the external tools as ordinary, unprivileged child
//! processes. It never elevates the process, never uses a shell, and
//! never guesses a result when a tool is missing or misbehaves.
//!
//! * [`discovery`] finds `tshark` / `dumpcap` by explicit path,
//!   environment variable, `PATH`, then well-known locations, and
//!   probes each candidate with `-v` before trusting it.
//! * [`args`] validates filters, field names, interface names, and
//!   paths as typed values; each value becomes one argv element.
//! * [`process`] bounds every run: per-stream output caps, a
//!   timeout, and cancellation from another thread.
//! * [`tshark`] dissects capture files with `-T fields` (primary
//!   structured mode) or `-T ek` / `-T json`, with name resolution
//!   always off (`-n`).
//! * [`dumpcap`] lists interfaces (`-D`) and captures to a
//!   `.pcapng` / `.pcap` file with a count, duration, or timeout.
//! * [`provenance`] records, for every run, the tool, executable
//!   path, version string, exact argv, input identity, exit status,
//!   and packet count. Nothing here is claimed from a mock: a run
//!   against a stub executable is identifiable from its provenance.
//!
//! Honest limits, not bugs to work around silently:
//!
//! * No real tshark/dumpcap exists on the development host used for
//!   this work, so validation is synthetic, against stub executables
//!   in `/tmp` (see the status log). Real-tool behaviour, live
//!   capture, and Wireshark version quirks are unverified.
//! * Timeout/cancel kills the direct child only, not a process
//!   group. tshark/dumpcap in these modes spawn no grandchildren.
//! * `-T ek` / `-T json` packets are returned as raw JSON lines
//!   with best-effort frame-number and layer extraction; the raw
//!   line is authoritative and layer order is not relied on.
//! * Windows `\\Device\\NPF_{GUID}` interface names are rejected
//!   rather than mangled; see [`args::InterfaceName`].
//! * `dumpcap -D` and `-G protocols` parsing is best-effort per
//!   line; unparseable lines are skipped or reported, never invented.

pub mod args;
pub mod discovery;
pub mod dumpcap;
pub mod error;
pub mod limits;
pub mod process;
pub mod provenance;
pub mod tshark;

pub use args::{CaptureFilter, DisplayFilter, FieldName, InterfaceName};
pub use discovery::{discover, DiscoveredTool, ToolKind, ToolSource};
pub use dumpcap::{
    parse_interface_line, parse_packets_captured, CaptureInterface, CaptureOutcome, Dumpcap,
    DumpcapOptions, RunningCapture,
};
pub use error::{DissectorError, Result};
pub use process::{BoundedOutput, ManagedProcess};
pub use provenance::{InputKind, InputRef, ToolProvenance};
pub use tshark::{
    default_fields, DissectedPacket, JsonFormat, JsonPacket, ProtocolInfo, Tshark,
    TsharkDissection, TsharkJsonDissection, TsharkOptions,
};
