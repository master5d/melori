//! MCP over stdio: newline-delimited JSON-RPC 2.0, tools only.
//!
//! Privacy: nothing here logs. Requests and results go to stdout only as the
//! protocol requires; error messages never quote dictation text.

use crate::store::{clamp_limit, DateRange, HistoryStore, StoreError};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

pub const SERVER_NAME: &str = "echo-history";
const PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

pub struct Server {
    db_path: PathBuf,
}

fn rpc_result(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tool_text(value: &Value, is_error: bool) -> Value {
    let text = match value {
        Value::String(s) => s.clone(),
        v => serde_json::to_string_pretty(v).unwrap_or_default(),
    };
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

fn date_props() -> Value {
    json!({
        "since": {
            "type": "string",
            "description": "Lower bound, inclusive: YYYY-MM-DD (UTC day), RFC 3339, or Unix seconds"
        },
        "until": {
            "type": "string",
            "description": "Upper bound, inclusive: YYYY-MM-DD (whole UTC day), RFC 3339, or Unix seconds"
        }
    })
}

fn tools() -> Value {
    let limit = json!({
        "type": "integer", "minimum": 1, "maximum": crate::store::MAX_LIMIT,
        "description": "Max entries to return (default 20)"
    });
    let mut list_props = date_props();
    list_props["limit"] = limit.clone();
    let mut search_props = date_props();
    search_props["limit"] = limit;
    search_props["query"] = json!({
        "type": "string",
        "description": "Case-insensitive substring matched against the dictation text"
    });
    let read_only = json!({ "readOnlyHint": true, "openWorldHint": false });
    json!([
        {
            "name": "list",
            "description": "List recent Echo dictations, newest first, optionally filtered by date.",
            "inputSchema": { "type": "object", "properties": list_props },
            "annotations": read_only,
        },
        {
            "name": "search",
            "description": "Search Echo dictations by text (case-insensitive substring), newest first.",
            "inputSchema": { "type": "object", "properties": search_props, "required": ["query"] },
            "annotations": read_only,
        },
        {
            "name": "get",
            "description": "Get one Echo dictation by id.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "integer" } },
                "required": ["id"]
            },
            "annotations": read_only,
        }
    ])
}

fn opt_str(args: &Map<String, Value>, key: &str) -> Result<Option<String>, StoreError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        // Unix seconds may arrive as a JSON number.
        Some(Value::Number(n)) => Ok(Some(n.to_string())),
        Some(_) => Err(StoreError::BadInput(format!("`{key}` must be a string"))),
    }
}

fn opt_range(args: &Map<String, Value>) -> Result<DateRange, StoreError> {
    DateRange::parse(
        opt_str(args, "since")?.as_deref(),
        opt_str(args, "until")?.as_deref(),
    )
}

fn opt_limit(args: &Map<String, Value>) -> Result<u32, StoreError> {
    match args.get("limit") {
        None | Some(Value::Null) => Ok(clamp_limit(None)),
        Some(v) => match v.as_i64() {
            Some(n) => Ok(clamp_limit(Some(n.max(0) as u64))),
            None => Err(StoreError::BadInput("`limit` must be an integer".into())),
        },
    }
}

impl Server {
    pub fn new(db_path: PathBuf) -> Self {
        Server { db_path }
    }

    /// Run one tool. The store is opened per call, so a database that appears
    /// after startup (first dictation) is picked up, and a missing one is a
    /// tool error rather than a dead server.
    fn call_tool(&self, name: &str, args: &Map<String, Value>) -> Result<Value, StoreError> {
        let run = |f: &dyn Fn(&HistoryStore) -> Result<Value, StoreError>| {
            let store = HistoryStore::open(&self.db_path)?;
            f(&store)
        };
        match name {
            "list" => {
                let range = opt_range(args)?;
                let limit = opt_limit(args)?;
                run(&|s| {
                    let entries = s.list(limit, range)?;
                    Ok(json!({ "count": entries.len(), "entries": entries }))
                })
            }
            "search" => {
                let query = opt_str(args, "query")?
                    .ok_or_else(|| StoreError::BadInput("`query` is required".into()))?;
                let range = opt_range(args)?;
                let limit = opt_limit(args)?;
                run(&|s| {
                    let entries = s.search(&query, limit, range)?;
                    Ok(json!({ "count": entries.len(), "entries": entries }))
                })
            }
            "get" => {
                let id = args
                    .get("id")
                    .and_then(|v| v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()))
                    .ok_or_else(|| StoreError::BadInput("`id` must be an integer".into()))?;
                run(&|s| s.get(id))
            }
            _ => unreachable!("tool name checked by caller"),
        }
    }

    fn dispatch(&self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "initialize" => {
                let requested = params.get("protocolVersion").and_then(Value::as_str);
                let version = requested
                    .filter(|v| PROTOCOL_VERSIONS.contains(v))
                    .unwrap_or(PROTOCOL_VERSIONS[0]);
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Read-only access to the user's local Echo dictation \
                        history: list, search, get. Returns dictation text and metadata only."
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or((INVALID_PARAMS, "missing tool name".to_owned()))?;
                if !matches!(name, "list" | "search" | "get") {
                    return Err((INVALID_PARAMS, format!("unknown tool: {name}")));
                }
                let empty = Map::new();
                let args = match params.get("arguments") {
                    None | Some(Value::Null) => &empty,
                    Some(Value::Object(m)) => m,
                    Some(_) => return Err((INVALID_PARAMS, "arguments must be an object".into())),
                };
                Ok(match self.call_tool(name, args) {
                    Ok(v) => tool_text(&v, false),
                    Err(e) => tool_text(&Value::String(e.to_string()), true),
                })
            }
            _ => Err((METHOD_NOT_FOUND, format!("method not found: {method}"))),
        }
    }

    /// Handle one line of input; `None` when no reply is due (notifications,
    /// blank lines).
    pub fn handle_line(&self, line: &str) -> Option<String> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => return Some(rpc_error(Value::Null, PARSE_ERROR, "parse error").to_string()),
        };
        let Some(obj) = msg.as_object() else {
            return Some(rpc_error(Value::Null, INVALID_REQUEST, "invalid request").to_string());
        };
        let method = obj.get("method").and_then(Value::as_str);
        let id = obj.get("id").cloned();
        match (method, id) {
            // Notification (e.g. notifications/initialized): never answered.
            (Some(_), None) => None,
            // A response from the client (we send no requests): ignore.
            (None, None) => None,
            (None, Some(id)) => {
                if obj.contains_key("result") || obj.contains_key("error") {
                    None
                } else {
                    Some(rpc_error(id, INVALID_REQUEST, "invalid request").to_string())
                }
            }
            (Some(method), Some(id)) => {
                let params = obj.get("params").cloned().unwrap_or(Value::Null);
                let reply = match self.dispatch(method, &params) {
                    Ok(result) => rpc_result(id, result),
                    Err((code, message)) => rpc_error(id, code, &message),
                };
                Some(reply.to_string())
            }
        }
    }
}
