//! Error type for the dissector crate.
//!
//! Implemented by hand on `std` only, so this crate adds no
//! dependencies and needs no lockfile change. Errors fail closed:
//! a missing tool, a bad argument, a timeout, or an oversized
//! output is an error, never a silent empty result.

use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::discovery::ToolKind;

/// Every failure mode of a managed TShark/dumpcap run.
#[derive(Debug)]
pub enum DissectorError {
    NotFound {
        tool: ToolKind,
        searched: Vec<PathBuf>,
    },
    InvalidExecutable {
        tool: ToolKind,
        path: PathBuf,
        reason: String,
    },
    InvalidArgument(String),
    InvalidPath {
        path: PathBuf,
        reason: String,
    },
    Timeout {
        tool: String,
        timeout_secs: u64,
    },
    Cancelled {
        tool: String,
    },
    OutputTooLarge {
        stream: &'static str,
        limit_bytes: usize,
    },
    InputTooLarge {
        actual_bytes: u64,
        limit_bytes: u64,
    },
    NonZeroExit {
        tool: String,
        status: String,
        stderr: String,
    },
    ParseFailed(String),
    Unsupported(String),
    Io(io::Error),
}

impl fmt::Display for DissectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { tool, searched } => {
                write!(f, "tool not found: {tool}; searched {searched:?}")
            }
            Self::InvalidExecutable { tool, path, reason } => {
                write!(f, "invalid executable for {tool} at {path:?}: {reason}")
            }
            Self::InvalidArgument(message) => write!(f, "invalid argument: {message}"),
            Self::InvalidPath { path, reason } => {
                write!(f, "invalid path {path:?}: {reason}")
            }
            Self::Timeout { tool, timeout_secs } => {
                write!(f, "timed out after {timeout_secs}s running {tool}")
            }
            Self::Cancelled { tool } => write!(f, "cancelled while running {tool}"),
            Self::OutputTooLarge {
                stream,
                limit_bytes,
            } => {
                write!(f, "{stream} output exceeded {limit_bytes} bytes")
            }
            Self::InputTooLarge {
                actual_bytes,
                limit_bytes,
            } => write!(
                f,
                "input is {actual_bytes} bytes, over the {limit_bytes} byte limit"
            ),
            Self::NonZeroExit {
                tool,
                status,
                stderr,
            } => {
                write!(f, "{tool} exited with status {status}: {stderr}")
            }
            Self::ParseFailed(message) => {
                write!(f, "could not parse tool output: {message}")
            }
            Self::Unsupported(message) => write!(f, "unsupported: {message}"),
            Self::Io(error) => write!(f, "I/O error: {error}"),
        }
    }
}

impl std::error::Error for DissectorError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for DissectorError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Short alias used across the crate.
pub type Result<T> = std::result::Result<T, DissectorError>;

/// Truncate text kept inside an error so an error never carries a
/// whole unbounded tool output.
pub fn truncate_error_text(text: &str) -> String {
    let text = text.trim();
    if text.len() <= crate::limits::MAX_ERROR_TEXT_BYTES {
        return text.to_string();
    }
    let mut kept = text[..crate::limits::MAX_ERROR_TEXT_BYTES].to_string();
    kept.push_str("... [truncated]");
    kept
}
