//! Provenance for every dissection and capture: which tool, which
//! executable, which arguments, which input, and what happened.
//!
//! Provenance is recorded, never guessed. A result produced from a
//! stub executable in a smoke run is identifiable as such from its
//! recorded executable path and version string; it is never presented
//! as a real Wireshark result. No packet bytes are stored here.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::discovery::{DiscoveredTool, ToolKind};

/// What a run consumed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InputKind {
    /// A capture file on disk.
    File,
    /// Bytes supplied by the caller (written to a temp file for tshark).
    Bytes,
    /// A live interface, for dumpcap captures.
    LiveInterface,
}

/// Identity of a run input, without its bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InputRef {
    pub kind: InputKind,
    /// Human-readable identity, e.g. a path or interface name.
    pub description: String,
    pub size_bytes: Option<u64>,
    pub path: Option<PathBuf>,
}

impl InputRef {
    pub fn file(path: &Path, size_bytes: u64) -> Self {
        Self {
            kind: InputKind::File,
            description: path.to_string_lossy().into_owned(),
            size_bytes: Some(size_bytes),
            path: Some(path.to_path_buf()),
        }
    }

    pub fn bytes(len: usize) -> Self {
        Self {
            kind: InputKind::Bytes,
            description: format!("{len} supplied bytes"),
            size_bytes: Some(len as u64),
            path: None,
        }
    }

    pub fn live_interface(name: &str) -> Self {
        Self {
            kind: InputKind::LiveInterface,
            description: name.to_string(),
            size_bytes: None,
            path: None,
        }
    }
}

/// Complete provenance for one tshark or dumpcap run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolProvenance {
    pub tool: ToolKind,
    pub executable_path: PathBuf,
    /// First line of `-v` output at discovery time.
    pub version: String,
    /// Exact argv passed to the tool (program excluded). No shell
    /// was involved, and no value here was shell-quoted or expanded.
    pub argv: Vec<String>,
    pub input: InputRef,
    pub started_at: SystemTime,
    pub finished_at: Option<SystemTime>,
    pub exit_status: Option<String>,
    pub packets: Option<usize>,
    pub output_truncated: bool,
    pub timed_out: bool,
    pub cancelled: bool,
}

impl ToolProvenance {
    pub fn new(tool: &DiscoveredTool, argv: Vec<String>, input: InputRef) -> Self {
        Self::new_at(tool, argv, input, SystemTime::now())
    }

    pub fn new_at(
        tool: &DiscoveredTool,
        argv: Vec<String>,
        input: InputRef,
        started_at: SystemTime,
    ) -> Self {
        Self {
            tool: tool.kind,
            executable_path: tool.path.clone(),
            version: tool.version.clone(),
            argv,
            input,
            started_at,
            finished_at: None,
            exit_status: None,
            packets: None,
            output_truncated: false,
            timed_out: false,
            cancelled: false,
        }
    }

    pub fn finish(&mut self, exit_status: String, packets: Option<usize>, output_truncated: bool) {
        self.finished_at = Some(SystemTime::now());
        self.exit_status = Some(exit_status);
        self.packets = packets;
        self.output_truncated = output_truncated;
    }

    pub fn duration(&self) -> Option<Duration> {
        self.finished_at
            .and_then(|finished| finished.duration_since(self.started_at).ok())
    }

    /// One-line audit summary, e.g. for a status log.
    pub fn describe(&self) -> String {
        let packets = match self.packets {
            Some(count) => format!("{count} packets"),
            None => "packet count unknown".to_string(),
        };
        let exit = self.exit_status.as_deref().unwrap_or("no exit status");
        format!(
            "{} {} ({}), input {}, {}, exit {}, truncated={}",
            self.tool.as_str(),
            self.version,
            self.executable_path.display(),
            self.input.description,
            packets,
            exit,
            self.output_truncated
        )
    }
}
