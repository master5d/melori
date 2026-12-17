//! Fixture-store tests: list / search / get on known data, empty store,
//! missing store, read-only guarantees, and the real binary over stdio.

use echo_history_mcp::server::Server;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The app's final schema (all `MIGRATIONS` in managers/history.rs applied).
const APP_SCHEMA: &str = "
    CREATE TABLE transcription_history (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        file_name TEXT NOT NULL,
        timestamp INTEGER NOT NULL,
        saved BOOLEAN NOT NULL DEFAULT 0,
        title TEXT NOT NULL,
        transcription_text TEXT NOT NULL,
        post_processed_text TEXT,
        post_process_prompt TEXT,
        post_process_requested BOOLEAN NOT NULL DEFAULT 0,
        duration_ms INTEGER,
        coach_metrics TEXT
    );
    PRAGMA user_version = 7;";

// 2026-01-01T10:00:00Z, 2026-01-02T10:00:00Z, 2026-01-03T10:00:00Z
const T1: i64 = 1767261600;
const T2: i64 = 1767348000;
const T3: i64 = 1767434400;

fn fixture(dir: &Path) -> PathBuf {
    let path = dir.join("history.db");
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch(APP_SCHEMA).unwrap();
    // (file_name, timestamp, transcription_text, post_processed_text, duration_ms)
    type Row<'a> = (&'a str, i64, &'a str, Option<&'a str>, Option<i64>);
    let rows: &[Row] = &[
        ("echo-1.wav", T1, "Купить молоко и хлеб", None, Some(2100)),
        (
            "echo-2.wav",
            T2,
            "deploy the staging build",
            Some("Deploy the STAGING build."),
            Some(3400),
        ),
        ("echo-3.wav", T3, "Позвонить маме про МОЛОКО", None, None),
    ];
    for (file, ts, text, pp, dur) in rows {
        conn.execute(
            "INSERT INTO transcription_history
               (file_name, timestamp, saved, title, transcription_text, post_processed_text,
                post_process_prompt, post_process_requested, duration_ms, coach_metrics)
             VALUES (?1, ?2, 0, ?3, ?4, ?5, 'SECRET-PROMPT', ?6, ?7, '{\"wpm\":1}')",
            rusqlite::params![file, ts, format!("title-{ts}"), text, pp, pp.is_some(), dur],
        )
        .unwrap();
    }
    path
}

fn empty_store(dir: &Path) -> PathBuf {
    let path = dir.join("history.db");
    Connection::open(&path)
        .unwrap()
        .execute_batch(APP_SCHEMA)
        .unwrap();
    path
}

/// Call a tool through the JSON-RPC layer; returns (payload, isError).
fn call(server: &Server, tool: &str, args: Value) -> (Value, bool) {
    let req = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": { "name": tool, "arguments": args }
    });
    let reply: Value =
        serde_json::from_str(&server.handle_line(&req.to_string()).unwrap()).unwrap();
    assert_eq!(reply["id"], 7);
    let result = &reply["result"];
    let text = result["content"][0]["text"].as_str().unwrap();
    let is_error = result["isError"].as_bool().unwrap();
    let payload = serde_json::from_str(text).unwrap_or(Value::String(text.to_owned()));
    (payload, is_error)
}

fn ids(payload: &Value) -> Vec<i64> {
    payload["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_i64().unwrap())
        .collect()
}

#[test]
fn list_newest_first_with_limit_and_dates() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::new(fixture(dir.path()));

    let (p, err) = call(&server, "list", json!({}));
    assert!(!err);
    assert_eq!(ids(&p), vec![3, 2, 1]);
    assert_eq!(p["count"], 3);

    let (p, _) = call(&server, "list", json!({ "limit": 2 }));
    assert_eq!(ids(&p), vec![3, 2]);

    let (p, _) = call(&server, "list", json!({ "since": "2026-01-02" }));
    assert_eq!(ids(&p), vec![3, 2]);

    let (p, _) = call(&server, "list", json!({ "until": "2026-01-02" }));
    assert_eq!(ids(&p), vec![2, 1]);

    let (p, _) = call(
        &server,
        "list",
        json!({ "since": "2026-01-02", "until": "2026-01-02" }),
    );
    assert_eq!(ids(&p), vec![2]);

    let (p, _) = call(&server, "list", json!({ "since": T3 }));
    assert_eq!(ids(&p), vec![3]);

    let (msg, err) = call(&server, "list", json!({ "since": "last week" }));
    assert!(err);
    assert!(msg.as_str().unwrap().contains("YYYY-MM-DD"));
}

#[test]
fn search_is_case_insensitive_and_covers_post_processed_text() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::new(fixture(dir.path()));

    // Cyrillic case folding (SQLite LIKE would miss "МОЛОКО").
    let (p, err) = call(&server, "search", json!({ "query": "молоко" }));
    assert!(!err);
    assert_eq!(ids(&p), vec![3, 1]);

    let (p, _) = call(&server, "search", json!({ "query": "staging BUILD." }));
    assert_eq!(ids(&p), vec![2]); // only the post-processed text has the dot

    let (p, _) = call(&server, "search", json!({ "query": "молоко", "limit": 1 }));
    assert_eq!(ids(&p), vec![3]);

    let (p, _) = call(
        &server,
        "search",
        json!({ "query": "молоко", "until": "2026-01-02" }),
    );
    assert_eq!(ids(&p), vec![1]);

    let (p, _) = call(&server, "search", json!({ "query": "nothing-like-this" }));
    assert_eq!(p["count"], 0);

    let (_, err) = call(&server, "search", json!({ "query": "   " }));
    assert!(err);
    let (_, err) = call(&server, "search", json!({}));
    assert!(err);
}

#[test]
fn get_returns_text_and_metadata_only() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::new(fixture(dir.path()));

    let (e, err) = call(&server, "get", json!({ "id": 2 }));
    assert!(!err);
    assert_eq!(
        e,
        json!({
            "id": 2,
            "timestamp": T2,
            "datetime_utc": "2026-01-02T10:00:00+00:00",
            "title": format!("title-{T2}"),
            "text": "Deploy the STAGING build.",
            "transcription_text": "deploy the staging build",
            "post_processed_text": "Deploy the STAGING build.",
            "duration_ms": 3400,
            "saved": false,
        })
    );

    // Raw text is `text` when there is no post-processing.
    let (e, _) = call(&server, "get", json!({ "id": 1 }));
    assert_eq!(e["text"], "Купить молоко и хлеб");
    assert_eq!(e["post_processed_text"], Value::Null);

    let (msg, err) = call(&server, "get", json!({ "id": 99 }));
    assert!(err);
    assert_eq!(msg, "no dictation with id 99");

    let (_, err) = call(&server, "get", json!({}));
    assert!(err);
}

#[test]
fn private_columns_never_leave_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::new(fixture(dir.path()));
    for (tool, args) in [
        ("list", json!({})),
        ("search", json!({ "query": "e" })),
        ("get", json!({ "id": 1 })),
    ] {
        let req = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": tool, "arguments": args }
        });
        let raw = server.handle_line(&req.to_string()).unwrap();
        for leak in [
            "echo-1.wav",
            "file_name",
            "SECRET-PROMPT",
            "coach_metrics",
            "wpm",
        ] {
            assert!(!raw.contains(leak), "{tool} leaked `{leak}`");
        }
    }
}

#[test]
fn empty_store_returns_empty_lists() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::new(empty_store(dir.path()));
    let (p, err) = call(&server, "list", json!({}));
    assert!(!err);
    assert_eq!(p, json!({ "count": 0, "entries": [] }));
    let (p, err) = call(&server, "search", json!({ "query": "x" }));
    assert!(!err);
    assert_eq!(p["count"], 0);
    let (_, err) = call(&server, "get", json!({ "id": 1 }));
    assert!(err);
}

#[test]
fn missing_store_is_a_clear_tool_error_and_is_not_created() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nope").join("history.db");
    let server = Server::new(path.clone());
    for (tool, args) in [
        ("list", json!({})),
        ("search", json!({ "query": "x" })),
        ("get", json!({ "id": 1 })),
    ] {
        let (msg, err) = call(&server, tool, args);
        assert!(err, "{tool} must report an error");
        let msg = msg.as_str().unwrap();
        assert!(msg.contains("not found"), "{msg}");
        assert!(msg.contains("--db"), "{msg}");
    }
    assert!(
        !path.exists(),
        "a read-only server must not create the database"
    );
}

#[test]
fn foreign_sqlite_file_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("other.db");
    Connection::open(&path)
        .unwrap()
        .execute_batch("CREATE TABLE t (x);")
        .unwrap();
    let (msg, err) = call(&Server::new(path), "list", json!({}));
    assert!(err);
    assert!(msg
        .as_str()
        .unwrap()
        .contains("not an Echo history database"));
}

#[test]
fn store_connection_refuses_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = fixture(dir.path());
    let before = std::fs::read(&path).unwrap();
    let server = Server::new(path.clone());
    call(&server, "list", json!({}));
    call(&server, "search", json!({ "query": "a" }));
    call(&server, "get", json!({ "id": 1 }));
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "database bytes changed"
    );
}

#[test]
fn protocol_handshake_and_errors() {
    let server = Server::new(PathBuf::from("/nonexistent/history.db"));
    let reply =
        |s: &str| -> Value { serde_json::from_str(&server.handle_line(s).unwrap()).unwrap() };

    let init = reply(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}"#,
    );
    assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(init["result"]["serverInfo"]["name"], "echo-history");
    assert!(init["result"]["capabilities"]["tools"].is_object());

    let init = reply(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#,
    );
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");

    assert_eq!(
        server.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
        None
    );
    assert_eq!(server.handle_line("   "), None);

    let tools = reply(r#"{"jsonrpc":"2.0","id":"a","method":"tools/list"}"#);
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["list", "search", "get"]);
    assert_eq!(tools["id"], "a");

    assert_eq!(
        reply(r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#)["result"],
        json!({})
    );
    assert_eq!(reply("{not json")["error"]["code"], -32700);
    assert_eq!(
        reply(r#"{"jsonrpc":"2.0","id":3,"method":"resources/write"}"#)["error"]["code"],
        -32601
    );
    assert_eq!(
        reply(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"delete"}}"#)
            ["error"]["code"],
        -32602
    );
}

/// The real binary over stdio: missing store → tool error, server keeps going.
#[test]
fn binary_over_stdio_survives_missing_store_then_serves_fixture() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.db");
    let mut child = Command::new(env!("CARGO_BIN_EXE_echo-history-mcp"))
        .arg("--db")
        .arg(&missing)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut write = move |s: &str| {
        writeln!(stdin, "{s}").unwrap();
        stdin.flush().unwrap();
    };
    let mut read = || -> Value {
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };

    // Owns stdin: dropping `send` closes it and ends the server.
    let mut send = move |s: &str| -> Value {
        write(s);
        read()
    };

    let init = send(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "echo-history");
    // Notification: no reply expected, the next read belongs to id 2.
    send(concat!(
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#
    ))["id"]
        .as_i64()
        .map(|id| assert_eq!(id, 9))
        .unwrap();

    let r = send(
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list","arguments":{}}}"#,
    );
    assert_eq!(r["id"], 2);
    assert_eq!(r["result"]["isError"], true);
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("not found"));

    // The app creates the database later — picked up without a restart.
    let fixture_path = fixture(dir.path());
    std::fs::rename(&fixture_path, &missing).unwrap();
    let r = send(
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get","arguments":{"id":3}}}"#,
    );
    assert_eq!(r["result"]["isError"], false);
    let entry: Value =
        serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(entry["text"], "Позвонить маме про МОЛОКО");

    drop(send);
    let status = child.wait().unwrap();
    assert!(status.success());
    // No logging: stderr stays empty for a normal session.
    let mut err = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut err).unwrap();
    assert_eq!(err, "");
}
