//! Explicit executable discovery for TShark and dumpcap.
//!
//! No shell is ever involved: the resolved executable path is passed
//! directly to `std::process::Command`, and every argument is a separate
//! argv element. Discovery order is explicit path, then the
//! `PACKETFLOW_TSHARK_PATH` / `PACKETFLOW_DUMPCAP_PATH` environment
//! variable, then `PATH`, then well-known install locations. A missing
//! tool is `DissectorError::NotFound`, never a guessed fallback, and a
//! found file whose `-v` probe does not identify it as the expected
//! tool is `DissectorError::InvalidExecutable`.

use std::env;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::{DissectorError, Result};
use crate::limits::{MAX_VERSION_BYTES, PROBE_TIMEOUT_SECS};
use crate::process::run_bounded;

/// Which external tool is being located.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ToolKind {
    TShark,
    Dumpcap,
}

impl ToolKind {
    /// Binary name used on `PATH` and in messages.
    pub fn as_str(self) -> &'static str {
        match self {
            ToolKind::TShark => "tshark",
            ToolKind::Dumpcap => "dumpcap",
        }
    }

    /// Environment variable holding an explicit path to this tool.
    pub fn env_var(self) -> &'static str {
        match self {
            ToolKind::TShark => "PACKETFLOW_TSHARK_PATH",
            ToolKind::Dumpcap => "PACKETFLOW_DUMPCAP_PATH",
        }
    }

    /// First line a genuine `-v` probe must start with.
    fn version_prefix(self) -> &'static str {
        match self {
            ToolKind::TShark => "TShark",
            ToolKind::Dumpcap => "Dumpcap",
        }
    }
}

impl fmt::Display for ToolKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where a discovered executable came from.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ToolSource {
    /// Caller-supplied path.
    ExplicitPath,
    /// `PACKETFLOW_<TOOL>_PATH` environment variable.
    Environment,
    /// Found while scanning `PATH`.
    PathSearch,
    /// Found in a well-known install location.
    WellKnown,
}

/// A located, version-probed TShark or dumpcap executable.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscoveredTool {
    pub kind: ToolKind,
    pub path: PathBuf,
    /// First line of `-v` output, for example `TShark (Wireshark) 4.2.0`.
    pub version: String,
    pub source: ToolSource,
}

impl DiscoveredTool {
    pub fn tool_name(&self) -> &'static str {
        self.kind.as_str()
    }
}

/// Locate and probe a tool using the standard search order.
pub fn discover(kind: ToolKind) -> Result<DiscoveredTool> {
    discover_with_explicit(kind, None)
}

/// Locate and probe a tool, preferring `explicit` when given.
///
/// An explicit path (argument or environment variable) that does not
/// exist, is not executable, or fails the version probe is an error:
/// it is never silently replaced by a different executable.
pub fn discover_with_explicit(kind: ToolKind, explicit: Option<&Path>) -> Result<DiscoveredTool> {
    let mut searched: Vec<PathBuf> = Vec::new();
    let mut last_probe_error: Option<DissectorError> = None;

    if let Some(path) = explicit {
        searched.push(path.to_path_buf());
        return probe_candidate(kind, path, ToolSource::ExplicitPath);
    }
    if let Ok(value) = env::var(kind.env_var()) {
        let value = value.trim().to_string();
        if !value.is_empty() {
            let path = PathBuf::from(value);
            searched.push(path.clone());
            return probe_candidate(kind, &path, ToolSource::Environment);
        }
    }

    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let candidate = dir.join(binary_name(kind));
            if searched.contains(&candidate) {
                continue;
            }
            searched.push(candidate.clone());
            if !is_executable(&candidate) {
                continue;
            }
            match probe_candidate(kind, &candidate, ToolSource::PathSearch) {
                Ok(tool) => return Ok(tool),
                Err(error) => last_probe_error = Some(error),
            }
        }
    }

    for dir in well_known_dirs() {
        let candidate = dir.join(binary_name(kind));
        if searched.contains(&candidate) {
            continue;
        }
        searched.push(candidate.clone());
        if !is_executable(&candidate) {
            continue;
        }
        match probe_candidate(kind, &candidate, ToolSource::WellKnown) {
            Ok(tool) => return Ok(tool),
            Err(error) => last_probe_error = Some(error),
        }
    }

    if let Some(error) = last_probe_error {
        return Err(error);
    }
    Err(DissectorError::NotFound {
        tool: kind,
        searched,
    })
}

fn binary_name(kind: ToolKind) -> String {
    if cfg!(windows) {
        format!("{}.exe", kind.as_str())
    } else {
        kind.as_str().to_string()
    }
}

fn well_known_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/opt/local/bin"),
        PathBuf::from("/usr/sbin"),
        PathBuf::from("/Applications/Wireshark.app/Contents/MacOS"),
        PathBuf::from("C:/Program Files/Wireshark"),
        PathBuf::from("C:/Program Files (x86)/Wireshark"),
    ];
    dirs.retain(|dir| dir.is_dir());
    dirs
}

/// True when `path` is a regular file the owner may execute.
/// Directories, missing files, and non-executable files are rejected.
pub fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        match path.metadata() {
            Ok(metadata) => metadata.permissions().mode() & 0o111 != 0,
            Err(_) => false,
        }
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn probe_candidate(kind: ToolKind, path: &Path, source: ToolSource) -> Result<DiscoveredTool> {
    if !is_executable(path) {
        return Err(DissectorError::InvalidExecutable {
            tool: kind,
            path: path.to_path_buf(),
            reason: "not an executable file".to_string(),
        });
    }
    let mut command = std::process::Command::new(path);
    command.arg("-v");
    let output = run_bounded(
        command,
        kind.as_str(),
        Duration::from_secs(PROBE_TIMEOUT_SECS),
        MAX_VERSION_BYTES,
    )?;
    if !output.status.success() {
        return Err(DissectorError::InvalidExecutable {
            tool: kind,
            path: path.to_path_buf(),
            reason: format!("version probe exited with status {}", output.status),
        });
    }
    let stdout = output.stdout_lossy();
    let first_line = stdout.lines().next().unwrap_or("").trim().to_string();
    if !first_line.starts_with(kind.version_prefix()) {
        return Err(DissectorError::InvalidExecutable {
            tool: kind,
            path: path.to_path_buf(),
            reason: format!("unexpected version output: {first_line}"),
        });
    }
    Ok(DiscoveredTool {
        kind,
        path: path.to_path_buf(),
        version: first_line,
        source,
    })
}
