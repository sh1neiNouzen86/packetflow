//! Safe argument handling for TShark and dumpcap.
//!
//! Arguments are validated typed values, never shell text. The process
//! layer passes each value as one argv element, so filter text, field
//! names, and interface names cannot inject extra flags or commands.
//! Validation rejects NUL and control characters, over-long values,
//! and values that look like a flag. A rejected value is an error;
//! it is never sanitised into a different value and run anyway.

use std::path::{Path, PathBuf};

use crate::error::{DissectorError, Result};
use crate::limits::{
    MAX_CAPTURE_FILE_BYTES, MAX_FIELD_NAME_LEN, MAX_FILTER_LEN, MAX_INTERFACE_NAME_LEN,
    MAX_TIMEOUT_SECS,
};

fn reject_control(value: &str, what: &str) -> Result<()> {
    if value.chars().any(|c| c.is_control() || c == '\u{7f}') {
        return Err(DissectorError::InvalidArgument(format!(
            "{what} must not contain control characters"
        )));
    }
    Ok(())
}

fn reject_leading_flag(value: &str, what: &str) -> Result<()> {
    if value.trim_start().starts_with('-') {
        return Err(DissectorError::InvalidArgument(format!(
            "{what} must not start with '-'"
        )));
    }
    Ok(())
}

/// A validated tshark display filter (`-Y`), e.g. `tcp.port == 443`.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct DisplayFilter(String);

impl DisplayFilter {
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(DissectorError::InvalidArgument(
                "display filter must not be empty".to_string(),
            ));
        }
        if value.len() > MAX_FILTER_LEN {
            return Err(DissectorError::InvalidArgument(format!(
                "display filter is {} bytes, over the {MAX_FILTER_LEN} byte limit",
                value.len()
            )));
        }
        reject_control(&value, "display filter")?;
        reject_leading_flag(&value, "display filter")?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A validated dumpcap capture filter (`-f`), e.g. `tcp port 443`.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct CaptureFilter(String);

impl CaptureFilter {
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(DissectorError::InvalidArgument(
                "capture filter must not be empty".to_string(),
            ));
        }
        if value.len() > MAX_FILTER_LEN {
            return Err(DissectorError::InvalidArgument(format!(
                "capture filter is {} bytes, over the {MAX_FILTER_LEN} byte limit",
                value.len()
            )));
        }
        reject_control(&value, "capture filter")?;
        reject_leading_flag(&value, "capture filter")?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A validated interface name, e.g. `eth0` or `en0`.
///
/// Allowed characters are ASCII letters, digits, `.`, `_`, `-`, `:`,
/// and `@`. Windows `\\Device\\NPF_{GUID}` names are not accepted:
/// they are rejected instead of mangled into a different interface.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct InterfaceName(String);

impl InterfaceName {
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        if value.is_empty() {
            return Err(DissectorError::InvalidArgument(
                "interface name must not be empty".to_string(),
            ));
        }
        if value.len() > MAX_INTERFACE_NAME_LEN {
            return Err(DissectorError::InvalidArgument(format!(
                "interface name is {} bytes, over the {MAX_INTERFACE_NAME_LEN} byte limit",
                value.len()
            )));
        }
        if value.starts_with('-') {
            return Err(DissectorError::InvalidArgument(
                "interface name must not start with '-'".to_string(),
            ));
        }
        if !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '@'))
        {
            return Err(DissectorError::InvalidArgument(format!(
                "interface name {value:?} contains a disallowed character"
            )));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A validated tshark field name, e.g. `ip.src` or `_ws.col.Protocol`.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct FieldName(String);

impl FieldName {
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        if value.is_empty() {
            return Err(DissectorError::InvalidArgument(
                "field name must not be empty".to_string(),
            ));
        }
        if value.len() > MAX_FIELD_NAME_LEN {
            return Err(DissectorError::InvalidArgument(format!(
                "field name is {} bytes, over the {MAX_FIELD_NAME_LEN} byte limit",
                value.len()
            )));
        }
        let mut chars = value.chars();
        match chars.next() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
            _ => {
                return Err(DissectorError::InvalidArgument(format!(
                    "field name {value:?} must start with a letter or '_'"
                )));
            }
        }
        if !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
            || value.contains("..")
            || value.ends_with('.')
        {
            return Err(DissectorError::InvalidArgument(format!(
                "field name {value:?} contains a disallowed character"
            )));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Validate a caller-supplied timeout in seconds.
pub fn timeout_from_secs(secs: u64) -> Result<std::time::Duration> {
    if secs == 0 || secs > MAX_TIMEOUT_SECS {
        return Err(DissectorError::InvalidArgument(format!(
            "timeout must be 1..={MAX_TIMEOUT_SECS} seconds, got {secs}"
        )));
    }
    Ok(std::time::Duration::from_secs(secs))
}

/// Validate an existing capture file used as tshark input.
pub fn validate_input_file(path: &Path, limit_bytes: u64) -> Result<u64> {
    let metadata = path
        .metadata()
        .map_err(|error| DissectorError::InvalidPath {
            path: path.to_path_buf(),
            reason: format!("cannot read metadata: {error}"),
        })?;
    if !metadata.is_file() {
        return Err(DissectorError::InvalidPath {
            path: path.to_path_buf(),
            reason: "not a regular file".to_string(),
        });
    }
    if metadata.len() > limit_bytes {
        return Err(DissectorError::InputTooLarge {
            actual_bytes: metadata.len(),
            limit_bytes,
        });
    }
    Ok(metadata.len())
}

/// Validate a dumpcap `-w` output path: parent must exist, the path
/// must not be a directory, and the extension must be `.pcapng` or
/// `.pcap`. The file itself may or may not exist yet.
pub fn validate_output_path(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(DissectorError::InvalidPath {
            path: path.to_path_buf(),
            reason: "output path must not be empty".to_string(),
        });
    }
    if path.is_dir() {
        return Err(DissectorError::InvalidPath {
            path: path.to_path_buf(),
            reason: "output path is a directory".to_string(),
        });
    }
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent {
        if !parent.is_dir() {
            return Err(DissectorError::InvalidPath {
                path: path.to_path_buf(),
                reason: format!("parent directory {parent:?} does not exist"),
            });
        }
    }
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("pcapng") || ext.eq_ignore_ascii_case("pcap") => {}
        _ => {
            return Err(DissectorError::InvalidPath {
                path: path.to_path_buf(),
                reason: "output path must end in .pcapng or .pcap".to_string(),
            });
        }
    }
    if path.exists() {
        let size = path.metadata().map(|m| m.len()).unwrap_or(0);
        if size > MAX_CAPTURE_FILE_BYTES {
            return Err(DissectorError::InputTooLarge {
                actual_bytes: size,
                limit_bytes: MAX_CAPTURE_FILE_BYTES,
            });
        }
    }
    Ok(path.to_path_buf())
}
