//! Managed TShark dissection of capture files.
//!
//! The UI and analysis layers stay unprivileged: tshark runs as an
//! ordinary child process, never with elevation, and never through a
//! shell. Two output modes are supported:
//!
//! * `-T fields`: caller-chosen columns, tab-separated, parsed in
//!   order. This is the primary structured mode.
//! * `-T ek` / `-T json`: one JSON object per packet, returned with
//!   the raw line intact. Layer order inside the JSON object is
//!   tshark output order; callers must not rely on it.
//!
//! Name resolution is always disabled (`-n`): dissection never
//! triggers DNS lookups. Input size, packet count, output size, and
//! runtime are all bounded.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use crate::args::{validate_input_file, DisplayFilter, FieldName};
use crate::discovery::{discover, DiscoveredTool, ToolKind};
use crate::error::{truncate_error_text, DissectorError, Result};
use crate::limits::{
    DEFAULT_TIMEOUT_SECS, MAX_FIELDS, MAX_INPUT_BYTES, MAX_OUTPUT_BYTES, MAX_PACKETS,
    MAX_SMALL_OUTPUT_BYTES, PROBE_TIMEOUT_SECS,
};
use crate::process::run_bounded;
use crate::provenance::{InputRef, ToolProvenance};

/// JSON output format for `dissect_json_file`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum JsonFormat {
    /// `-T ek`: Elasticsearch bulk JSON, one object per packet.
    Ek,
    /// `-T json`: one JSON object per packet under `_source.layers`.
    Json,
}

impl JsonFormat {
    fn as_str(self) -> &'static str {
        match self {
            JsonFormat::Ek => "ek",
            JsonFormat::Json => "json",
        }
    }
}

/// Options for one tshark dissection run.
#[derive(Clone, Debug)]
pub struct TsharkOptions {
    pub display_filter: Option<DisplayFilter>,
    /// Empty means the default field set (see `default_fields`).
    pub fields: Vec<FieldName>,
    pub max_packets: usize,
    pub timeout_secs: u64,
    pub max_output_bytes: usize,
}

impl Default for TsharkOptions {
    fn default() -> Self {
        Self {
            display_filter: None,
            fields: Vec::new(),
            max_packets: 10_000,
            timeout_secs: DEFAULT_TIMEOUT_SECS,
            max_output_bytes: MAX_OUTPUT_BYTES,
        }
    }
}

impl TsharkOptions {
    pub fn with_display_filter(mut self, filter: DisplayFilter) -> Self {
        self.display_filter = Some(filter);
        self
    }

    pub fn with_fields(mut self, fields: Vec<FieldName>) -> Result<Self> {
        if fields.len() > MAX_FIELDS {
            return Err(DissectorError::InvalidArgument(format!(
                "{} fields requested, over the {MAX_FIELDS} limit",
                fields.len()
            )));
        }
        self.fields = fields;
        Ok(self)
    }

    pub fn with_max_packets(mut self, max_packets: usize) -> Result<Self> {
        if max_packets == 0 || max_packets > MAX_PACKETS {
            return Err(DissectorError::InvalidArgument(format!(
                "max_packets must be 1..={MAX_PACKETS}, got {max_packets}"
            )));
        }
        self.max_packets = max_packets;
        Ok(self)
    }

    pub fn with_timeout_secs(mut self, timeout_secs: u64) -> Result<Self> {
        self.timeout_secs = crate::args::timeout_from_secs(timeout_secs)?.as_secs();
        Ok(self)
    }

    pub fn with_max_output_bytes(mut self, max_output_bytes: usize) -> Result<Self> {
        if max_output_bytes == 0 || max_output_bytes > MAX_OUTPUT_BYTES {
            return Err(DissectorError::InvalidArgument(format!(
                "max_output_bytes must be 1..={MAX_OUTPUT_BYTES}, got {max_output_bytes}"
            )));
        }
        self.max_output_bytes = max_output_bytes;
        Ok(self)
    }

    fn validate(&self) -> Result<()> {
        if self.fields.len() > MAX_FIELDS {
            return Err(DissectorError::InvalidArgument(format!(
                "{} fields requested, over the {MAX_FIELDS} limit",
                self.fields.len()
            )));
        }
        if self.max_packets == 0 || self.max_packets > MAX_PACKETS {
            return Err(DissectorError::InvalidArgument(format!(
                "max_packets must be 1..={MAX_PACKETS}, got {}",
                self.max_packets
            )));
        }
        crate::args::timeout_from_secs(self.timeout_secs)?;
        Ok(())
    }

    fn effective_fields(&self) -> Result<Vec<FieldName>> {
        if !self.fields.is_empty() {
            return Ok(self.fields.clone());
        }
        default_fields()
    }
}

/// Default `-T fields` column set, in output order.
pub fn default_fields() -> Result<Vec<FieldName>> {
    [
        "frame.number",
        "frame.time_epoch",
        "_ws.col.Protocol",
        "_ws.col.Info",
        "ip.src",
        "ip.dst",
        "tcp.srcport",
        "tcp.dstport",
        "udp.srcport",
        "udp.dstport",
    ]
    .iter()
    .map(|name| FieldName::new(*name))
    .collect()
}

/// One packet from `-T fields` dissection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DissectedPacket {
    pub frame_number: Option<u64>,
    pub timestamp_ns: Option<u64>,
    /// Protocol names from `_ws.col.Protocol`, when that column was
    /// requested; empty otherwise.
    pub protocols: Vec<String>,
    /// Text from `_ws.col.Info`, when that column was requested.
    pub info: String,
    /// Every requested field, in requested order, as (name, value).
    pub fields: Vec<(String, String)>,
}

/// Result of a `-T fields` dissection.
#[derive(Clone, Debug)]
pub struct TsharkDissection {
    pub packets: Vec<DissectedPacket>,
    /// True when tshark output was capped and packets may be missing.
    pub truncated: bool,
    pub provenance: ToolProvenance,
}

/// One packet from `-T ek` / `-T json` dissection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JsonPacket {
    pub frame_number: Option<u64>,
    /// Layer names other than `frame`, best-effort from the JSON
    /// line; the raw line is authoritative.
    pub protocols: Vec<String>,
    /// The complete raw JSON line for this packet, verbatim.
    pub raw: String,
}

/// Result of a `-T ek` / `-T json` dissection.
#[derive(Clone, Debug)]
pub struct TsharkJsonDissection {
    pub packets: Vec<JsonPacket>,
    pub truncated: bool,
    pub provenance: ToolProvenance,
}

/// One protocol from `tshark -G protocols`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProtocolInfo {
    pub name: String,
    /// Remaining tab-separated columns, joined for display.
    pub description: String,
}

/// A discovered tshark executable, ready to dissect files.
#[derive(Debug)]
pub struct Tshark {
    tool: DiscoveredTool,
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

impl Tshark {
    /// Discover tshark using the standard search order.
    pub fn discover() -> Result<Self> {
        Self::with_tool(discover(ToolKind::TShark)?)
    }

    pub fn with_tool(tool: DiscoveredTool) -> Result<Self> {
        if tool.kind != ToolKind::TShark {
            return Err(DissectorError::InvalidArgument(format!(
                "expected a tshark tool, got {}",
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

    /// Dissect a capture file with `-T fields`.
    pub fn dissect_fields_file(
        &self,
        path: &Path,
        options: &TsharkOptions,
    ) -> Result<TsharkDissection> {
        options.validate()?;
        let input_size = validate_input_file(path, MAX_INPUT_BYTES)?;
        let fields = options.effective_fields()?;
        let mut argv: Vec<String> = vec![
            "-r".to_string(),
            path.to_string_lossy().into_owned(),
            "-n".to_string(),
            "-T".to_string(),
            "fields".to_string(),
            "-E".to_string(),
            "separator=\t".to_string(),
        ];
        for field in &fields {
            argv.push("-e".to_string());
            argv.push(field.as_str().to_string());
        }
        if let Some(filter) = &options.display_filter {
            argv.push("-Y".to_string());
            argv.push(filter.as_str().to_string());
        }
        argv.push("-c".to_string());
        argv.push(options.max_packets.to_string());
        let started = SystemTime::now();
        let mut command = std::process::Command::new(&self.tool.path);
        command.args(&argv);
        let output = run_bounded(
            command,
            self.tool.tool_name(),
            Duration::from_secs(options.timeout_secs),
            options.max_output_bytes,
        )?;
        output.check_status(self.tool.tool_name())?;
        let stdout = output.stdout_lossy();
        let packets = parse_fields_output(&stdout, &fields, output.stdout_truncated)?;
        let mut provenance =
            ToolProvenance::new_at(&self.tool, argv, InputRef::file(path, input_size), started);
        provenance.finish(
            output.status.to_string(),
            Some(packets.len()),
            output.stdout_truncated || output.stderr_truncated,
        );
        Ok(TsharkDissection {
            packets,
            truncated: output.stdout_truncated,
            provenance,
        })
    }

    /// Dissect caller-supplied capture bytes with `-T fields`.
    ///
    /// Bytes are written to a uniquely named temp file, dissected,
    /// and the temp file is removed. The file is never left behind
    /// on the success path; removal is best-effort on failure.
    pub fn dissect_fields_bytes(
        &self,
        bytes: &[u8],
        options: &TsharkOptions,
    ) -> Result<TsharkDissection> {
        if bytes.len() as u64 > MAX_INPUT_BYTES {
            return Err(DissectorError::InputTooLarge {
                actual_bytes: bytes.len() as u64,
                limit_bytes: MAX_INPUT_BYTES,
            });
        }
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let tmp: PathBuf = std::env::temp_dir().join(format!(
            "packetflow-dissector-{}-{counter}.pcapng",
            std::process::id()
        ));
        std::fs::write(&tmp, bytes)?;
        let result = self.dissect_fields_file(&tmp, options);
        let _ = std::fs::remove_file(&tmp);
        let mut result = result?;
        result.provenance.input = InputRef::bytes(bytes.len());
        Ok(result)
    }

    /// Dissect a capture file with `-T ek` or `-T json`.
    pub fn dissect_json_file(
        &self,
        path: &Path,
        options: &TsharkOptions,
        format: JsonFormat,
    ) -> Result<TsharkJsonDissection> {
        options.validate()?;
        let input_size = validate_input_file(path, MAX_INPUT_BYTES)?;
        let mut argv: Vec<String> = vec![
            "-r".to_string(),
            path.to_string_lossy().into_owned(),
            "-n".to_string(),
            "-T".to_string(),
            format.as_str().to_string(),
        ];
        if let Some(filter) = &options.display_filter {
            argv.push("-Y".to_string());
            argv.push(filter.as_str().to_string());
        }
        argv.push("-c".to_string());
        argv.push(options.max_packets.to_string());
        let started = SystemTime::now();
        let mut command = std::process::Command::new(&self.tool.path);
        command.args(&argv);
        let output = run_bounded(
            command,
            self.tool.tool_name(),
            Duration::from_secs(options.timeout_secs),
            options.max_output_bytes,
        )?;
        output.check_status(self.tool.tool_name())?;
        let stdout = output.stdout_lossy();
        let packets = parse_json_output(&stdout, options.max_packets, output.stdout_truncated)?;
        let mut provenance =
            ToolProvenance::new_at(&self.tool, argv, InputRef::file(path, input_size), started);
        provenance.finish(
            output.status.to_string(),
            Some(packets.len()),
            output.stdout_truncated || output.stderr_truncated,
        );
        Ok(TsharkJsonDissection {
            packets,
            truncated: output.stdout_truncated,
            provenance,
        })
    }

    /// List protocols tshark knows, via `tshark -G protocols`.
    /// Parsing is best-effort per line: the first tab-separated
    /// column is the name, the rest become the description.
    pub fn list_protocols(&self) -> Result<Vec<ProtocolInfo>> {
        let argv: Vec<String> = vec!["-G".to_string(), "protocols".to_string()];
        let mut command = std::process::Command::new(&self.tool.path);
        command.args(&argv);
        let output = run_bounded(
            command,
            self.tool.tool_name(),
            Duration::from_secs(PROBE_TIMEOUT_SECS),
            MAX_SMALL_OUTPUT_BYTES * 4,
        )?;
        output.check_status(self.tool.tool_name())?;
        let mut protocols = Vec::new();
        for line in output.stdout_lossy().lines() {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split('\t');
            let name = match parts.next() {
                Some(name) if !name.trim().is_empty() => name.trim().to_string(),
                _ => continue,
            };
            let description = parts.collect::<Vec<&str>>().join(" | ").trim().to_string();
            protocols.push(ProtocolInfo { name, description });
        }
        Ok(protocols)
    }
}

fn parse_fields_output(
    stdout: &str,
    fields: &[FieldName],
    truncated: bool,
) -> Result<Vec<DissectedPacket>> {
    let mut packets = Vec::new();
    let mut lines: Vec<&str> = stdout.lines().collect();
    if truncated && !stdout.ends_with('\n') {
        lines.pop();
    }
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let mut parts: Vec<&str> = line.split('\t').collect();
        if parts.len() > fields.len() {
            return Err(DissectorError::ParseFailed(format!(
                "fields line has {} columns, expected {}: {}",
                parts.len(),
                fields.len(),
                truncate_error_text(line)
            )));
        }
        while parts.len() < fields.len() {
            parts.push("");
        }
        let mut packet = DissectedPacket {
            frame_number: None,
            timestamp_ns: None,
            protocols: Vec::new(),
            info: String::new(),
            fields: Vec::new(),
        };
        for (field, value) in fields.iter().zip(parts.iter()) {
            let name = field.as_str();
            packet.fields.push((name.to_string(), value.to_string()));
            match name {
                "frame.number" => packet.frame_number = value.parse::<u64>().ok(),
                "frame.time_epoch" => {
                    if let Ok(epoch) = value.parse::<f64>() {
                        if epoch.is_finite() && epoch >= 0.0 {
                            packet.timestamp_ns = Some((epoch * 1_000_000_000.0) as u64);
                        }
                    }
                }
                "_ws.col.Protocol" => {
                    packet.protocols = value
                        .split([':', ','])
                        .map(|part| part.trim().to_string())
                        .filter(|part| !part.is_empty())
                        .collect();
                }
                "_ws.col.Info" => packet.info = value.to_string(),
                _ => {}
            }
        }
        packets.push(packet);
    }
    Ok(packets)
}

fn matching_brace(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut i = open;
    while i < bytes.len() {
        let byte = bytes[i];
        if escaped {
            escaped = false;
        } else if in_string {
            if byte == 92 {
                escaped = true;
            } else if byte == 34 {
                in_string = false;
            }
        } else if byte == 34 {
            in_string = true;
        } else if byte == 123 {
            depth += 1;
        } else if byte == 125 {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn find_key_value(bytes: &[u8], key: &str, from: usize, to: usize) -> Option<usize> {
    let mut pattern = vec![34u8];
    pattern.extend_from_slice(key.as_bytes());
    pattern.push(34);
    let mut start = from;
    while start + pattern.len() <= to && start + pattern.len() <= bytes.len() {
        if bytes[start..start + pattern.len()] == pattern[..] {
            let mut i = start + pattern.len();
            while i < to && (bytes[i] == 32 || bytes[i] == 9) {
                i += 1;
            }
            if i < to && bytes[i] == 58 {
                i += 1;
                while i < to && (bytes[i] == 32 || bytes[i] == 9) {
                    i += 1;
                }
                if i < to {
                    return Some(i);
                }
                return None;
            }
        }
        start += 1;
    }
    None
}

fn top_level_keys(bytes: &[u8], open: usize, close: usize) -> Vec<String> {
    let mut keys = Vec::new();
    let mut depth = 1usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut start = 0usize;
    let mut i = open + 1;
    while i < close && i < bytes.len() {
        let byte = bytes[i];
        if escaped {
            escaped = false;
        } else if in_string {
            if byte == 92 {
                escaped = true;
            } else if byte == 34 {
                in_string = false;
                let text = String::from_utf8_lossy(&bytes[start..i]).into_owned();
                let mut j = i + 1;
                while j < close && (bytes[j] == 32 || bytes[j] == 9) {
                    j += 1;
                }
                if depth == 1 && j < close && bytes[j] == 58 {
                    keys.push(text);
                }
            }
        } else if byte == 34 {
            in_string = true;
            start = i + 1;
        } else if byte == 123 || byte == 91 {
            depth += 1;
        } else if byte == 125 || byte == 93 {
            depth -= 1;
        }
        i += 1;
    }
    keys
}

fn value_as_u64(bytes: &[u8], mut i: usize, end: usize) -> Option<u64> {
    while i < end && (bytes[i] == 32 || bytes[i] == 9) {
        i += 1;
    }
    if i >= end {
        return None;
    }
    if bytes[i] == 34 {
        let mut j = i + 1;
        let mut escaped = false;
        while j < end {
            if escaped {
                escaped = false;
            } else if bytes[j] == 92 {
                escaped = true;
            } else if bytes[j] == 34 {
                break;
            }
            j += 1;
        }
        if j >= end {
            return None;
        }
        return std::str::from_utf8(&bytes[i + 1..j])
            .ok()?
            .parse::<u64>()
            .ok();
    }
    if bytes[i] == 91 {
        return value_as_u64(bytes, i + 1, end);
    }
    let start = i;
    while i < end && bytes[i] >= 48 && bytes[i] <= 57 {
        i += 1;
    }
    if i == start {
        return None;
    }
    std::str::from_utf8(&bytes[start..i])
        .ok()?
        .parse::<u64>()
        .ok()
}

fn frame_number_from_layers(bytes: &[u8], open: usize, close: usize) -> Option<u64> {
    let frame_value = find_key_value(bytes, "frame", open, close)?;
    if frame_value >= bytes.len() || bytes[frame_value] != 123 {
        return None;
    }
    let frame_close = matching_brace(bytes, frame_value)?;
    let number_value = find_key_value(bytes, "frame.number", frame_value, frame_close)?;
    value_as_u64(bytes, number_value, frame_close)
}

fn parse_json_output(stdout: &str, max_packets: usize, truncated: bool) -> Result<Vec<JsonPacket>> {
    let mut packets = Vec::new();
    let mut lines: Vec<&str> = stdout.lines().collect();
    if truncated && !stdout.ends_with('\n') {
        lines.pop();
    }
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if packets.len() >= max_packets {
            break;
        }
        let bytes = line.as_bytes();
        if !line.starts_with('{')
            || !line.ends_with('}')
            || matching_brace(bytes, 0) != Some(bytes.len() - 1)
        {
            return Err(DissectorError::ParseFailed(format!(
                "invalid JSON packet line: {}",
                truncate_error_text(line)
            )));
        }
        let mut packet = JsonPacket {
            frame_number: None,
            protocols: Vec::new(),
            raw: line.to_string(),
        };
        if let Some(layers_value) = find_key_value(bytes, "layers", 0, bytes.len()) {
            if layers_value < bytes.len() && bytes[layers_value] == 123 {
                if let Some(layers_close) = matching_brace(bytes, layers_value) {
                    packet.protocols = top_level_keys(bytes, layers_value, layers_close)
                        .into_iter()
                        .filter(|name| name != "frame")
                        .collect();
                    packet.frame_number =
                        frame_number_from_layers(bytes, layers_value, layers_close);
                }
            }
        }
        packets.push(packet);
    }
    Ok(packets)
}
