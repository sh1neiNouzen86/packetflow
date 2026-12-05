//! PacketFlow mcp-server: bounded stdio MCP server (M5).
//!
//! Read-only analysis plus new-file filtered export. Packet payloads
//! are treated as untrusted data and never executed. No DNS or TLS
//! identity is decoded or guessed: there is no DNS/TLS parser in the
//! foundation crates, so `get_dns_queries` and `get_tls_hosts` return
//! an explicit unavailable result instead of fabricated values.
//!
//! Transport is newline-delimited JSON-RPC 2.0 on stdio, one message
//! per line, each line capped at 1 MiB. The session store path is the
//! first CLI argument or `PACKETFLOW_STORE_PATH`; with neither set,
//! `list_captures` reports store-not-configured and the other tools
//! work from an explicit `capture_path`.

pub mod server;
pub mod tools;

use std::io;
use std::path::PathBuf;

use thiserror::Error;

/// Errors from the MCP server. No payload bytes are included.
#[derive(Debug, Error)]
pub enum Error {
    #[error("io: {0}")]
    Io(#[from] io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("storage: {0}")]
    Storage(#[from] storage::Error),
    #[error("filter: {0}")]
    Filter(#[from] filter_engine::FilterError),
    #[error("pcapng: {0}")]
    Pcapng(#[from] pcapng::Error),
    #[error("{0}")]
    Message(String),
}

pub fn invalid(message: impl Into<String>) -> Error {
    Error::Message(message.into())
}

/// Run the stdio JSON-RPC loop until stdin closes. Returns Ok on a
/// clean EOF.
pub fn run_stdio(store_path: Option<PathBuf>) -> Result<(), Error> {
    server::run_stdio(store_path)
}
