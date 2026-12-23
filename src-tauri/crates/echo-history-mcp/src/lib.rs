//! Read-only MCP server (stdio) over Echo's local dictation history.
//!
//! Tauri-free: reads the SQLite database the app writes
//! (`<app_data_dir>/history.db`, see `src-tauri/src/managers/history.rs`).
//! No writes, no network, no logging of dictation content.

pub mod server;
pub mod store;
