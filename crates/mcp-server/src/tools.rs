use std::fs::File;
use std::path::{Path, PathBuf};

use filter_engine::Filter;
use packet_core::{parse_ip, TransportProtocol};
use pcapng::{read_capture, write_capture, Capture};
use serde_json::{json, Value};
use storage::{ListOptions, Provenance, SessionStatus};

use crate::{invalid, Error};

pub struct Context {
    pub store: Option<storage::Store>,
}

pub fn tool_list() -> Value {
    json!([
        {
            "name": "list_captures",
            "description": "List capture sessions from the SQLite session store, newest first.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100 },
                    "offset": { "type": "integer", "minimum": 0 },
                    "status": { "type": "string", "enum": ["recording", "completed", "failed", "cancelled"] },
                    "provenance": { "type": "string", "enum": ["local", "paired", "imported", "unknown"] },
                    "tag": { "type": "string" }
                }
            }
        },
        {
            "name": "packet_summary",
            "description": "Summarize packets in a capture file by IP summary; unparseable packets are counted, never fabricated.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string" },
                    "capture_path": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 1000 },
                    "offset": { "type": "integer", "minimum": 0 }
                }
            }
        },
        {
            "name": "get_dns_queries",
            "description": "DNS queries in a capture. Unavailable: no DNS parser exists in the foundation crates, so no queries are decoded or guessed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string" },
                    "capture_path": { "type": "string" }
                }
            }
        },
        {
            "name": "get_tls_hosts",
            "description": "TLS hosts in a capture. Unavailable: no TLS parser exists and TLS identity is never guessed from ports.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string" },
                    "capture_path": { "type": "string" }
                }
            }
        },
        {
            "name": "export_filtered_capture",
            "description": "Write definite filter matches to a new .pcapng file. New-file-only: refuses an existing output and never overwrites the source.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string" },
                    "capture_path": { "type": "string" },
                    "output_path": { "type": "string" },
                    "filter": { "type": "object" }
                },
                "required": ["output_path"]
            }
        }
    ])
}

pub fn call(ctx: &Context, name: &str, args: &Value) -> Result<Value, Error> {
    let args = if args.is_object() {
        args.clone()
    } else if args.is_null() {
        json!({})
    } else {
        return Err(invalid("arguments must be an object"));
    };
    match name {
        "list_captures" => list_captures(ctx, &args),
        "packet_summary" => packet_summary(ctx, &args),
        "get_dns_queries" => get_dns_queries(ctx, &args),
        "get_tls_hosts" => get_tls_hosts(ctx, &args),
        "export_filtered_capture" => export_filtered_capture(ctx, &args),
        other => Err(invalid(format!("unknown tool: {other}"))),
    }
}

fn arg_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

fn arg_u32(args: &Value, key: &str, default: u32, max: u32) -> Result<u32, Error> {
    match args.get(key) {
        None => Ok(default),
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| invalid(format!("{key} must be a non-negative integer")))?;
            if n > u64::from(max) {
                return Err(invalid(format!("{key} must be <= {max}")));
            }
            Ok(n as u32)
        }
    }
}

fn protocol_name(protocol: TransportProtocol) -> &'static str {
    match protocol {
        TransportProtocol::Tcp => "tcp",
        TransportProtocol::Udp => "udp",
        TransportProtocol::Icmp => "icmp",
        TransportProtocol::Icmpv6 => "icmpv6",
        TransportProtocol::Other(_) => "other",
    }
}

fn resolve_capture(ctx: &Context, args: &Value) -> Result<PathBuf, Error> {
    if let Some(id) = arg_str(args, "session_id") {
        let store = ctx.store.as_ref().ok_or_else(|| {
            invalid("store_not_configured: session_id requires a session store; pass capture_path instead or configure PACKETFLOW_STORE_PATH")
        })?;
        let session = store
            .get(&id)?
            .ok_or_else(|| invalid(format!("session_not_found: {id}")))?;
        return Ok(PathBuf::from(session.capture_path));
    }
    arg_str(args, "capture_path")
        .map(PathBuf::from)
        .ok_or_else(|| invalid("capture_path or session_id is required"))
}

fn load_capture(path: &Path) -> Result<Capture, Error> {
    let meta = std::fs::metadata(path).map_err(Error::Io)?;
    if !meta.is_file() {
        return Err(invalid(format!(
            "capture_path is not a file: {}",
            path.display()
        )));
    }
    let mut file = File::open(path)?;
    Ok(read_capture(&mut file)?)
}

fn list_captures(ctx: &Context, args: &Value) -> Result<Value, Error> {
    let store = ctx.store.as_ref().ok_or_else(|| {
        invalid("store_not_configured: list_captures requires a session store; set PACKETFLOW_STORE_PATH or pass the store path as the first argument")
    })?;
    let limit = arg_u32(args, "limit", 20, 100)?;
    let offset = arg_u32(args, "offset", 0, u32::MAX)?;
    let status = match arg_str(args, "status") {
        Some(s) => Some(
            s.parse::<SessionStatus>()
                .map_err(|e| invalid(format!("invalid status: {e}")))?,
        ),
        None => None,
    };
    let provenance = match arg_str(args, "provenance") {
        Some(s) => Some(
            s.parse::<Provenance>()
                .map_err(|e| invalid(format!("invalid provenance: {e}")))?,
        ),
        None => None,
    };
    let tag = arg_str(args, "tag");
    let opts = ListOptions {
        limit,
        offset,
        status,
        provenance,
        tag,
    };
    let sessions = store.list(&opts)?;
    Ok(json!({ "sessions": sessions, "count": sessions.len() }))
}

fn packet_summary(ctx: &Context, args: &Value) -> Result<Value, Error> {
    let path = resolve_capture(ctx, args)?;
    let capture = load_capture(&path)?;
    let limit = arg_u32(args, "limit", 100, 1000)? as usize;
    let offset = arg_u32(args, "offset", 0, u32::MAX)? as usize;
    let mut parsed = 0usize;
    let mut unparsed = 0usize;
    let mut by_protocol = [0u64; 5];
    for packet in &capture.packets {
        match parse_ip(&packet.data) {
            Ok(summary) => {
                parsed += 1;
                let slot = match summary.protocol {
                    TransportProtocol::Tcp => 0,
                    TransportProtocol::Udp => 1,
                    TransportProtocol::Icmp => 2,
                    TransportProtocol::Icmpv6 => 3,
                    TransportProtocol::Other(_) => 4,
                };
                by_protocol[slot] += 1;
            }
            Err(_) => unparsed += 1,
        }
    }
    let summaries: Vec<Value> = capture
        .packets
        .iter()
        .enumerate()
        .skip(offset)
        .take(limit)
        .map(|(index, packet)| match parse_ip(&packet.data) {
            Ok(summary) => json!({
                "index": index,
                "timestamp_ns": packet.timestamp_ns,
                "original_len": packet.original_len,
                "data_len": packet.data.len(),
                "parse_ok": true,
                "ip_version": summary.ip_version,
                "source": summary.source.to_string(),
                "destination": summary.destination.to_string(),
                "protocol": protocol_name(summary.protocol),
                "source_port": summary.source_port,
                "destination_port": summary.destination_port,
                "fragmented": summary.fragmented
            }),
            Err(e) => json!({
                "index": index,
                "timestamp_ns": packet.timestamp_ns,
                "original_len": packet.original_len,
                "data_len": packet.data.len(),
                "parse_ok": false,
                "parse_error": e.to_string()
            }),
        })
        .collect();
    Ok(json!({
        "capture_path": path.to_string_lossy(),
        "packet_count": capture.packets.len(),
        "parsed": parsed,
        "unparsed": unparsed,
        "by_protocol": {
            "tcp": by_protocol[0],
            "udp": by_protocol[1],
            "icmp": by_protocol[2],
            "icmpv6": by_protocol[3],
            "other": by_protocol[4]
        },
        "offset": offset,
        "limit": limit,
        "summaries": summaries
    }))
}

fn capture_packet_count(ctx: &Context, args: &Value) -> Result<Option<usize>, Error> {
    if arg_str(args, "session_id").is_some() || arg_str(args, "capture_path").is_some() {
        let path = resolve_capture(ctx, args)?;
        Ok(Some(load_capture(&path)?.packets.len()))
    } else {
        Ok(None)
    }
}

fn get_dns_queries(ctx: &Context, args: &Value) -> Result<Value, Error> {
    let packet_count = capture_packet_count(ctx, args)?;
    Ok(json!({
        "queries": [],
        "count": 0,
        "available": false,
        "reason": "dns_parsing_unavailable: no DNS parser exists in packet-core or filter-engine; DNS payloads are treated as untrusted data and are not decoded",
        "packet_count": packet_count
    }))
}

fn get_tls_hosts(ctx: &Context, args: &Value) -> Result<Value, Error> {
    let packet_count = capture_packet_count(ctx, args)?;
    Ok(json!({
        "hosts": [],
        "count": 0,
        "available": false,
        "reason": "tls_identity_unavailable: no TLS parser exists in packet-core; TLS identity is never guessed from ports",
        "packet_count": packet_count
    }))
}

fn export_filtered_capture(ctx: &Context, args: &Value) -> Result<Value, Error> {
    let source = resolve_capture(ctx, args)?;
    let output = arg_str(args, "output_path").ok_or_else(|| invalid("output_path is required"))?;
    let output_path = PathBuf::from(&output);
    if output_path.extension().and_then(|e| e.to_str()) != Some("pcapng") {
        return Err(invalid("output_path must end in .pcapng"));
    }
    if output_path.exists() {
        return Err(invalid(format!(
            "output_exists: {} already exists; export is new-file-only",
            output_path.display()
        )));
    }
    let parent = output_path.parent().unwrap_or(Path::new(""));
    if !parent.as_os_str().is_empty() && !parent.exists() {
        return Err(invalid(format!(
            "output parent directory does not exist: {}",
            parent.display()
        )));
    }
    let source_canonical = source.canonicalize().map_err(Error::Io)?;
    let parent_canonical = if parent.as_os_str().is_empty() {
        std::env::current_dir()?
    } else {
        parent.canonicalize().map_err(Error::Io)?
    };
    if let Some(name) = output_path.file_name() {
        if parent_canonical.join(name) == source_canonical {
            return Err(invalid("output_path must differ from the source capture"));
        }
    }
    let capture = load_capture(&source)?;
    let filter: Filter = match args.get("filter") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone())?,
        _ => Filter::default(),
    };
    filter.validate()?;
    let filtered: Vec<pcapng::Packet> = capture
        .packets
        .iter()
        .filter(|packet| {
            parse_ip(&packet.data)
                .map(|summary| filter.is_definite_match(&summary, packet.timestamp_ns))
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    let exported = filtered.len();
    let out_capture = Capture {
        interfaces: capture.interfaces.clone(),
        packets: filtered,
    };
    let mut file = File::create_new(&output_path)?;
    write_capture(&mut file, &out_capture)?;
    Ok(json!({
        "output_path": output,
        "input_packets": capture.packets.len(),
        "exported_packets": exported,
        "excluded_packets": capture.packets.len() - exported
    }))
}
