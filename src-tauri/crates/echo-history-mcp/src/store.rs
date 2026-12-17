//! Read-only access to Echo's dictation history (`history.db`).
//!
//! The app owns the database: `src-tauri/src/managers/history.rs` creates it at
//! `<app_data_dir>/history.db` (table `transcription_history`, `timestamp` in
//! Unix seconds UTC). This module never writes: the connection is opened with
//! `SQLITE_OPEN_READ_ONLY` (so a missing file is never created) and
//! `PRAGMA query_only` on top.

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row};
use serde_json::{json, Value};
use std::fmt;
use std::path::{Path, PathBuf};

/// Same file name the app uses (`HistoryManager::new`).
pub const DB_FILE_NAME: &str = "history.db";
/// Env override for the database path (takes precedence over the app layout).
pub const DB_ENV_VAR: &str = "ECHO_HISTORY_DB";

/// The app's Tauri config — the bundle identifier names the app data dir.
const TAURI_CONF: &str = include_str!("../../../tauri.conf.json");

/// Columns this server reads. Everything else in the row (audio `file_name`,
/// `post_process_prompt`, `coach_metrics`) is deliberately never selected.
const COLUMNS: &str =
    "id, timestamp, saved, title, transcription_text, post_processed_text, duration_ms";

pub const MAX_LIMIT: u32 = 500;
pub const DEFAULT_LIMIT: u32 = 20;

#[derive(Debug)]
pub enum StoreError {
    /// The database file does not exist (Echo never ran, or wrong path).
    Missing(PathBuf),
    /// The file exists but is not an Echo history database.
    NotHistory(PathBuf),
    /// No path could be resolved (no data dir on this platform).
    NoPath(String),
    /// A bad argument from the caller (date format, empty query, ...).
    BadInput(String),
    NotFound(i64),
    Sqlite(rusqlite::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Missing(p) => write!(
                f,
                "Echo history database not found at {} — has Echo recorded anything on this \
                 machine? Override the path with --db <path> or {DB_ENV_VAR}.",
                p.display()
            ),
            StoreError::NotHistory(p) => write!(
                f,
                "{} is not an Echo history database (no transcription_history table)",
                p.display()
            ),
            StoreError::NoPath(why) => write!(f, "cannot locate Echo history database: {why}"),
            StoreError::BadInput(why) => write!(f, "invalid arguments: {why}"),
            StoreError::NotFound(id) => write!(f, "no dictation with id {id}"),
            // SQLite error messages describe the failure, never row contents.
            StoreError::Sqlite(e) => write!(f, "history database error: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        StoreError::Sqlite(e)
    }
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Bundle identifier from the app's `tauri.conf.json` (`lab.melori.app` in melori).
pub fn app_identifier() -> String {
    serde_json::from_str::<Value>(TAURI_CONF)
        .ok()
        .and_then(|v| v.get("identifier")?.as_str().map(str::to_owned))
        .expect("tauri.conf.json must carry an `identifier`")
}

/// Mirror of `src-tauri/src/portable.rs::is_valid_portable_marker` (read-only:
/// the legacy-marker upgrade the app performs is not repeated here).
fn is_portable_marker(path: &Path) -> bool {
    std::fs::read_to_string(path)
        .map(|s| {
            let t = s.trim();
            t.starts_with("Echo Portable Mode") || t.starts_with("Handy Portable Mode")
        })
        .unwrap_or(false)
}

/// Resolve `history.db` the way the app does, with explicit overrides first:
/// 1. `--db <path>`; 2. `$ECHO_HISTORY_DB`;
/// 3. portable mode — a valid `portable` marker next to this executable (or a
///    legacy marker beside an existing `Data/`) → `<exe_dir>/Data/history.db`;
/// 4. `<platform data dir>/<identifier>/history.db` — Tauri's `app_data_dir()`
///    (`~/.local/share`, `~/Library/Application Support`, `%APPDATA%`).
pub fn resolve_db_path(
    cli: Option<PathBuf>,
    env: Option<PathBuf>,
    exe_dir: Option<&Path>,
    data_dir: Option<PathBuf>,
) -> Result<PathBuf> {
    if let Some(p) = cli.or(env) {
        return Ok(p);
    }
    if let Some(dir) = exe_dir {
        let marker = dir.join("portable");
        let data = dir.join("Data");
        if is_portable_marker(&marker) || (marker.exists() && data.exists()) {
            return Ok(data.join(DB_FILE_NAME));
        }
    }
    match data_dir {
        Some(d) => Ok(d.join(app_identifier()).join(DB_FILE_NAME)),
        None => Err(StoreError::NoPath(
            "the platform has no user data directory; pass --db <path>".into(),
        )),
    }
}

/// Inclusive-lower / exclusive-upper bounds on `timestamp` (Unix seconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateRange {
    pub from: i64,
    pub until_excl: i64,
}

impl Default for DateRange {
    fn default() -> Self {
        DateRange {
            from: i64::MIN,
            until_excl: i64::MAX,
        }
    }
}

/// Parse a date bound: `YYYY-MM-DD` (UTC day), RFC 3339, or Unix seconds.
/// For `until`, a bare date covers that whole day.
fn parse_bound(raw: &str, is_until: bool) -> Result<i64> {
    let s = raw.trim();
    if let Ok(n) = s.parse::<i64>() {
        return Ok(if is_until { n.saturating_add(1) } else { n });
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        let t = dt.timestamp();
        return Ok(if is_until { t.saturating_add(1) } else { t });
    }
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        let day = if is_until {
            d.succ_opt().unwrap_or(d)
        } else {
            d
        };
        return Ok(day.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp());
    }
    Err(StoreError::BadInput(format!(
        "date `{s}` is not YYYY-MM-DD, RFC 3339 or Unix seconds"
    )))
}

impl DateRange {
    pub fn parse(since: Option<&str>, until: Option<&str>) -> Result<Self> {
        let mut r = DateRange::default();
        if let Some(s) = since {
            r.from = parse_bound(s, false)?;
        }
        if let Some(u) = until {
            r.until_excl = parse_bound(u, true)?;
        }
        Ok(r)
    }
}

pub fn clamp_limit(limit: Option<u64>) -> u32 {
    match limit {
        None => DEFAULT_LIMIT,
        Some(n) => n.clamp(1, MAX_LIMIT as u64) as u32,
    }
}

/// One dictation as exposed to MCP clients: text + metadata only.
fn entry_json(row: &Row<'_>) -> rusqlite::Result<Value> {
    let id: i64 = row.get("id")?;
    let ts: i64 = row.get("timestamp")?;
    let raw: String = row.get("transcription_text")?;
    let processed: Option<String> = row.get("post_processed_text")?;
    // `text` is what the user ended up with: the post-processed version when
    // there is one, the raw transcription otherwise. Both are returned.
    let text = processed
        .as_deref()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or(&raw)
        .to_owned();
    let datetime = DateTime::<Utc>::from_timestamp(ts, 0).map(|d| d.to_rfc3339());
    Ok(json!({
        "id": id,
        "timestamp": ts,
        "datetime_utc": datetime,
        "title": row.get::<_, String>("title")?,
        "text": text,
        "transcription_text": raw,
        "post_processed_text": processed,
        "duration_ms": row.get::<_, Option<i64>>("duration_ms")?,
        "saved": row.get::<_, bool>("saved")?,
    }))
}

pub struct HistoryStore {
    conn: Connection,
}

impl HistoryStore {
    /// Open read-only. A missing file is an error, never created.
    pub fn open(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Err(StoreError::Missing(path.to_path_buf()));
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.pragma_update(None, "query_only", true)?;
        // The app may be writing a fresh dictation right now.
        conn.busy_timeout(std::time::Duration::from_secs(2))?;
        let has_table: bool = conn
            .query_row(
                "SELECT COUNT(*) > 0 FROM sqlite_master \
                 WHERE type = 'table' AND name = 'transcription_history'",
                [],
                |r| r.get(0),
            )
            .map_err(|_| StoreError::NotHistory(path.to_path_buf()))?;
        if !has_table {
            return Err(StoreError::NotHistory(path.to_path_buf()));
        }
        Ok(HistoryStore { conn })
    }

    /// Newest first, optionally within a date range.
    pub fn list(&self, limit: u32, range: DateRange) -> Result<Vec<Value>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM transcription_history \
             WHERE timestamp >= ?1 AND timestamp < ?2 \
             ORDER BY timestamp DESC, id DESC LIMIT ?3"
        ))?;
        let rows = stmt.query_map((range.from, range.until_excl, limit), entry_json)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Case-insensitive substring search over the raw and post-processed text,
    /// newest first. Matching runs in Rust: SQLite's LIKE folds ASCII only,
    /// and dictations are often Cyrillic.
    pub fn search(&self, query: &str, limit: u32, range: DateRange) -> Result<Vec<Value>> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Err(StoreError::BadInput("`query` must not be empty".into()));
        }
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM transcription_history \
             WHERE timestamp >= ?1 AND timestamp < ?2 \
             ORDER BY timestamp DESC, id DESC"
        ))?;
        let mut rows = stmt.query((range.from, range.until_excl))?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let raw: String = row.get("transcription_text")?;
            let processed: Option<String> = row.get("post_processed_text")?;
            let hit = raw.to_lowercase().contains(&needle)
                || processed.is_some_and(|p| p.to_lowercase().contains(&needle));
            if hit {
                out.push(entry_json(row)?);
                if out.len() >= limit as usize {
                    break;
                }
            }
        }
        Ok(out)
    }

    pub fn get(&self, id: i64) -> Result<Value> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM transcription_history WHERE id = ?1"),
                [id],
                entry_json,
            )
            .optional()?
            .ok_or(StoreError::NotFound(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_comes_from_tauri_conf() {
        assert_eq!(app_identifier(), "lab.melori.app");
    }

    #[test]
    fn resolve_prefers_cli_then_env() {
        let cli = PathBuf::from("/x/cli.db");
        let env = PathBuf::from("/x/env.db");
        let got = resolve_db_path(Some(cli.clone()), Some(env.clone()), None, None).unwrap();
        assert_eq!(got, cli);
        let got = resolve_db_path(None, Some(env.clone()), None, None).unwrap();
        assert_eq!(got, env);
    }

    #[test]
    fn resolve_default_uses_app_data_dir_layout() {
        let got = resolve_db_path(None, None, None, Some(PathBuf::from("/data"))).unwrap();
        assert_eq!(got, PathBuf::from("/data/lab.melori.app/history.db"));
    }

    #[test]
    fn resolve_portable_marker() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("portable"), "Echo Portable Mode").unwrap();
        let got =
            resolve_db_path(None, None, Some(dir.path()), Some(PathBuf::from("/data"))).unwrap();
        assert_eq!(got, dir.path().join("Data").join("history.db"));
    }

    #[test]
    fn resolve_empty_marker_without_data_is_not_portable() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("portable"), "").unwrap();
        let got =
            resolve_db_path(None, None, Some(dir.path()), Some(PathBuf::from("/data"))).unwrap();
        assert_eq!(got, PathBuf::from("/data/lab.melori.app/history.db"));
    }

    #[test]
    fn resolve_without_any_dir_is_an_error() {
        assert!(matches!(
            resolve_db_path(None, None, None, None),
            Err(StoreError::NoPath(_))
        ));
    }

    #[test]
    fn date_bounds() {
        let r = DateRange::parse(Some("2026-01-02"), Some("2026-01-02")).unwrap();
        assert_eq!(r.from, 1767312000); // 2026-01-02T00:00:00Z
        assert_eq!(r.until_excl, 1767312000 + 86400);
        let r = DateRange::parse(Some("100"), Some("200")).unwrap();
        assert_eq!((r.from, r.until_excl), (100, 201));
        let r = DateRange::parse(Some("2026-01-02T03:00:00+03:00"), None).unwrap();
        assert_eq!(r.from, 1767312000);
        assert!(DateRange::parse(Some("yesterday"), None).is_err());
    }

    #[test]
    fn limit_is_clamped() {
        assert_eq!(clamp_limit(None), DEFAULT_LIMIT);
        assert_eq!(clamp_limit(Some(0)), 1);
        assert_eq!(clamp_limit(Some(10_000)), MAX_LIMIT);
    }

    /// Drift guard: every column this server selects must exist in the app's
    /// migrations.
    #[test]
    fn selected_columns_exist_in_app_schema() {
        let app = include_str!("../../../src/managers/history.rs");
        for col in COLUMNS.split(", ") {
            assert!(app.contains(col), "column `{col}` missing from app schema");
        }
        assert!(app.contains("app_data_dir.join(\"history.db\")"));
    }
}
