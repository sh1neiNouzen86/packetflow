use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::{invalid, tools, Error};

const MAX_LINE_BYTES: usize = 1_048_576;
const PROTOCOL_VERSION: &str = "2025-03-26";

pub fn run_stdio(store_path: Option<PathBuf>) -> Result<(), Error> {
    let store = match store_path {
        Some(path) => Some(storage::Store::open(&path)?),
        None => None,
    };
    let ctx = tools::Context { store };
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = BufWriter::new(stdout.lock());
    loop {
        let line = match read_bounded_line(&mut reader)? {
            Some(line) => line,
            None => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = handle_line(&ctx, &line) {
            writer.write_all(response.as_bytes())?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn read_bounded_line(reader: &mut dyn BufRead) -> Result<Option<String>, Error> {
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            if buf.is_empty() {
                return Ok(None);
            }
            return Ok(Some(String::from_utf8(buf).map_err(|e| {
                invalid(format!("request is not valid UTF-8: {e}"))
            })?));
        }
        if let Some(pos) = chunk.iter().position(|b| *b == b'\n') {
            buf.extend_from_slice(&chunk[..pos]);
            reader.consume(pos + 1);
            if buf.len() > MAX_LINE_BYTES {
                return Err(invalid("request line exceeds 1 MiB"));
            }
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
            return Ok(Some(String::from_utf8(buf).map_err(|e| {
                invalid(format!("request is not valid UTF-8: {e}"))
            })?));
        }
        if buf.len() + chunk.len() > MAX_LINE_BYTES {
            return Err(invalid("request line exceeds 1 MiB"));
        }
        let len = chunk.len();
        buf.extend_from_slice(chunk);
        reader.consume(len);
    }
}

fn handle_line(ctx: &tools::Context, line: &str) -> Option<String> {
    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(e) => {
            return Some(error_response(
                Value::Null,
                -32700,
                format!("parse error: {e}"),
            ))
        }
    };
    value.get("id")?;
    let id = value.get("id").cloned().unwrap_or(Value::Null);
    let method = match value.get("method").and_then(|m| m.as_str()) {
        Some(method) => method,
        None => {
            return Some(error_response(
                id,
                -32600,
                "invalid request: missing method".to_string(),
            ))
        }
    };
    match method {
        "initialize" => Some(success_response(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "packetflow-mcp", "version": "0.1.0" }
            }),
        )),
        "ping" => Some(success_response(id, json!({}))),
        "tools/list" => Some(success_response(id, json!({ "tools": tools::tool_list() }))),
        "tools/call" => {
            let params = value.get("params").cloned().unwrap_or(Value::Null);
            let name = params
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string();
            let args = params.get("arguments").cloned().unwrap_or(Value::Null);
            match tools::call(ctx, &name, &args) {
                Ok(result) => Some(success_response(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": serde_json::to_string(&result).unwrap_or_default() }],
                        "isError": false
                    }),
                )),
                Err(e) => Some(success_response(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": e.to_string() }],
                        "isError": true
                    }),
                )),
            }
        }
        _ => Some(error_response(
            id,
            -32601,
            format!("method not found: {method}"),
        )),
    }
}

fn success_response(id: Value, result: Value) -> String {
    serde_json::to_string(&json!({ "jsonrpc": "2.0", "id": id, "result": result }))
        .unwrap_or_default()
}

fn error_response(id: Value, code: i64, message: String) -> String {
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    }))
    .unwrap_or_default()
}
