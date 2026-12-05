//! Managed dumpcap capture to a file.
//!
//! dumpcap runs as an ordinary child process, never elevated, never
//! through a shell. Captures always go to a caller-chosen `.pcapng`
//! (or `.pcap`) file with an explicit packet count, duration, or
//! caller timeout, so a capture cannot run forever or grow without
//! bound. `start_capture` returns a handle that can be cancelled
//! from another thread; `capture` blocks until the run finishes.
//! A partial file may remain after a timeout or cancel; the error
//! does not claim otherwise.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::args::{timeout_from_secs, validate_output_path, CaptureFilter, InterfaceName};
use crate::discovery::{discover, DiscoveredTool, ToolKind};
use crate::error::{DissectorError, Result};
use crate::limits::{
    CAPTURE_GRACE_SECS, DEFAULT_TIMEOUT_SECS, MAX_CAPTURE_FILE_BYTES, MAX_SMALL_OUTPUT_BYTES,
    MAX_SNAPLEN, MAX_TIMEOUT_SECS, PROBE_TIMEOUT_SECS,
};
use crate::process::{run_bounded, ManagedProcess};
use crate::provenance::{InputRef, ToolProvenance};

/// One interface from `dumpcap -D`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureInterface {
    pub index: u32,
    pub name: String,
    pub description: Option<String>,
}

/// Parse one `dumpcap -D` line, e.g. `1. eth0 (Ethernet)`.
/// Returns `None` for lines that do not match that shape.
pub fn parse_interface_line(line: &str) -> Option<CaptureInterface> {
    let line = line.trim();
    let (number, rest) = line.split_once(". ")?;
    let index: u32 = number.trim().parse().ok()?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let (name, description) = match rest.rfind(" (") {
        Some(at) if rest.ends_with(')') => {
            let name = rest[..at].trim().to_string();
            let description = rest[at + 2..rest.len() - 1].trim().to_string();
            (name, Some(description))
        }
        _ => (rest.to_string(), None),
    };
    if name.is_empty() {
        return None;
    }
    Some(CaptureInterface {
        index,
        name,
        description,
    })
}

/// Options for one dumpcap capture run.
#[derive(Clone, Debug)]
pub struct DumpcapOptions {
    pub interface: InterfaceName,
    pub output_path: PathBuf,
    pub packet_count: Option<u32>,
    pub duration_secs: Option<u64>,
    pub snaplen: Option<u32>,
    pub capture_filter: Option<CaptureFilter>,
    pub timeout_secs: u64,
}

impl DumpcapOptions {
    pub fn new(interface: InterfaceName, output_path: impl Into<PathBuf>) -> Result<Self> {
        let output_path = validate_output_path(&output_path.into())?;
        Ok(Self {
            interface,
            output_path,
            packet_count: None,
            duration_secs: None,
            snaplen: None,
            capture_filter: None,
            timeout_secs: DEFAULT_TIMEOUT_SECS,
        })
    }

    pub fn with_packet_count(mut self, count: u32) -> Result<Self> {
        if count == 0 {
            return Err(DissectorError::InvalidArgument(
                "packet count must be at least 1".to_string(),
            ));
        }
        self.packet_count = Some(count);
        Ok(self)
    }

    pub fn with_duration_secs(mut self, secs: u64) -> Result<Self> {
        if secs == 0 || secs > MAX_TIMEOUT_SECS {
            return Err(DissectorError::InvalidArgument(format!(
                "capture duration must be 1..={MAX_TIMEOUT_SECS} seconds, got {secs}"
            )));
        }
        self.duration_secs = Some(secs);
        Ok(self)
    }

    pub fn with_snaplen(mut self, snaplen: u32) -> Result<Self> {
        if snaplen == 0 || snaplen > MAX_SNAPLEN {
            return Err(DissectorError::InvalidArgument(format!(
                "snaplen must be 1..={MAX_SNAPLEN}, got {snaplen}"
            )));
        }
        self.snaplen = Some(snaplen);
        Ok(self)
    }

    pub fn with_capture_filter(mut self, filter: CaptureFilter) -> Self {
        self.capture_filter = Some(filter);
        self
    }

    pub fn with_timeout_secs(mut self, timeout_secs: u64) -> Result<Self> {
        self.timeout_secs = timeout_from_secs(timeout_secs)?.as_secs();
        Ok(self)
    }

    fn validate(&self) -> Result<()> {
        validate_output_path(&self.output_path)?;
        timeout_from_secs(self.timeout_secs)?;
        Ok(())
    }

    /// Effective wait: a duration capture gets its duration plus
    /// grace; otherwise the caller timeout applies.
    fn effective_timeout(&self) -> Duration {
        match self.duration_secs {
            Some(secs) => Duration::from_secs(secs.saturating_add(CAPTURE_GRACE_SECS)),
            None => Duration::from_secs(self.timeout_secs),
        }
    }

    fn argv(&self) -> Vec<String> {
        let mut argv: Vec<String> = vec![
            "-i".to_string(),
            self.interface.as_str().to_string(),
            "-w".to_string(),
            self.output_path.to_string_lossy().into_owned(),
            "-P".to_string(),
        ];
        if let Some(count) = self.packet_count {
            argv.push("-c".to_string());
            argv.push(count.to_string());
        }
        if let Some(secs) = self.duration_secs {
            argv.push("-a".to_string());
            argv.push(format!("duration:{secs}"));
        }
        if let Some(snaplen) = self.snaplen {
            argv.push("-s".to_string());
            argv.push(snaplen.to_string());
        }
        if let Some(filter) = &self.capture_filter {
            argv.push("-f".to_string());
            argv.push(filter.as_str().to_string());
        }
        argv
    }
}

/// Outcome of a finished dumpcap capture.
#[derive(Clone, Debug)]
pub struct CaptureOutcome {
    pub output_path: PathBuf,
    pub file_size_bytes: u64,
    /// Parsed from dumpcap statistics output when present; `None`
    /// means dumpcap did not report a count, not zero packets.
    pub packets_written: Option<u64>,
    pub provenance: ToolProvenance,
}

/// A running dumpcap capture. Cancel from any thread with `cancel`;
/// finish with `wait`.
#[derive(Debug)]
pub struct RunningCapture {
    process: ManagedProcess,
    tool: DiscoveredTool,
    options: DumpcapOptions,
    argv: Vec<String>,
    started: SystemTime,
}

impl RunningCapture {
    pub fn cancel(&self) {
        self.process.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.process.is_cancelled()
    }

    pub fn output_path(&self) -> &Path {
        &self.options.output_path
    }

    /// Wait for the capture to finish, timing out after the
    /// effective timeout. On timeout or cancel the output file may
    /// be partial; the error carries no outcome for it.
    pub fn wait(self, timeout: Duration) -> Result<CaptureOutcome> {
        let Self {
            process,
            tool,
            options,
            argv,
            started,
        } = self;
        let output = process.wait_timeout(timeout)?;
        output.check_status(tool.tool_name())?;
        let metadata = std::fs::metadata(&options.output_path).map_err(|error| {
            DissectorError::InvalidPath {
                path: options.output_path.clone(),
                reason: format!("dumpcap finished but output file is missing: {error}"),
            }
        })?;
        if metadata.len() > MAX_CAPTURE_FILE_BYTES {
            return Err(DissectorError::OutputTooLarge {
                stream: "capture file",
                limit_bytes: MAX_CAPTURE_FILE_BYTES as usize,
            });
        }
        let combined = format!("{}\n{}", output.stdout_lossy(), output.stderr_lossy());
        let packets_written = parse_packets_captured(&combined);
        let mut provenance = ToolProvenance::new_at(
            &tool,
            argv,
            InputRef::live_interface(options.interface.as_str()),
            started,
        );
        provenance.finish(
            output.status.to_string(),
            packets_written.map(|count| count as usize),
            output.stdout_truncated || output.stderr_truncated,
        );
        Ok(CaptureOutcome {
            output_path: options.output_path.clone(),
            file_size_bytes: metadata.len(),
            packets_written,
            provenance,
        })
    }
}

/// Best-effort parse of `Packets captured: N` from dumpcap output.
/// Returns `None` when the line is absent; that is not an error.
pub fn parse_packets_captured(text: &str) -> Option<u64> {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Packets captured:") {
            let digits: String = rest
                .trim()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(count) = digits.parse::<u64>() {
                return Some(count);
            }
        }
    }
    None
}

/// A discovered dumpcap executable, ready to list interfaces and
/// capture to files.
#[derive(Debug)]
pub struct Dumpcap {
    tool: DiscoveredTool,
}

impl Dumpcap {
    /// Discover dumpcap using the standard search order.
    pub fn discover() -> Result<Self> {
        Self::with_tool(discover(ToolKind::Dumpcap)?)
    }

    pub fn with_tool(tool: DiscoveredTool) -> Result<Self> {
        if tool.kind != ToolKind::Dumpcap {
            return Err(DissectorError::InvalidArgument(format!(
                "expected a dumpcap tool, got {}",
                tool.kind.as_str()
            )));
        }
        Ok(Self { tool })
    }

    pub fn tool(&self) -> &DiscoveredTool {
        &self.tool
    }

    pub fn version(&self) -> &str {
        &self.tool.version
    }

    /// List interfaces via `dumpcap -D`.
    pub fn list_interfaces(&self) -> Result<Vec<CaptureInterface>> {
        let argv: Vec<String> = vec!["-D".to_string()];
        let mut command = std::process::Command::new(&self.tool.path);
        command.args(&argv);
        let output = run_bounded(
            command,
            self.tool.tool_name(),
            Duration::from_secs(PROBE_TIMEOUT_SECS),
            MAX_SMALL_OUTPUT_BYTES,
        )?;
        output.check_status(self.tool.tool_name())?;
        let mut interfaces = Vec::new();
        for line in output.stdout_lossy().lines() {
            if let Some(interface) = parse_interface_line(line) {
                interfaces.push(interface);
            }
        }
        if interfaces.is_empty() {
            return Err(DissectorError::ParseFailed(
                "dumpcap -D returned no interfaces".to_string(),
            ));
        }
        Ok(interfaces)
    }

    /// Start a capture; cancel it with `RunningCapture::cancel`,
    /// finish it with `RunningCapture::wait`.
    pub fn start_capture(&self, options: DumpcapOptions) -> Result<RunningCapture> {
        options.validate()?;
        let argv = options.argv();
        let mut command = std::process::Command::new(&self.tool.path);
        command.args(&argv);
        let process =
            ManagedProcess::spawn(command, self.tool.tool_name(), MAX_SMALL_OUTPUT_BYTES)?;
        Ok(RunningCapture {
            process,
            tool: self.tool.clone(),
            options,
            argv,
            started: SystemTime::now(),
        })
    }

    /// Run a capture to completion with the effective timeout.
    pub fn capture(&self, options: DumpcapOptions) -> Result<CaptureOutcome> {
        let timeout = options.effective_timeout();
        let running = self.start_capture(options)?;
        running.wait(timeout)
    }
}
