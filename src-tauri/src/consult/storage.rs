//! Where melori keeps client data: status, folder probe and the storage move.
//! The move itself (order, verification, rollback, journal) lives in
//! `melori_consult::storage_move::orchestrate`; this file only implements its steps on the live app.

use super::engine::EngineManager;
use crate::settings;
use melori_consult::storage_move::{
    self, JournalEntry, MoveFailure, MoveRequest, MoveSteps, ProbeInfo,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

const ENGINE_STOP_TIMEOUT: Duration = Duration::from_secs(30);
const ENGINE_READY_TIMEOUT: Duration = Duration::from_secs(60);
const TRASH_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, Serialize, Type)]
pub struct StorageStatus {
    /// The directory the engine actually uses.
    pub path: String,
    pub chosen: bool,
    pub default_path: String,
    pub overridden_by_env: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, Type)]
pub struct StorageProbe {
    pub encryption: String,
    pub writable: bool,
    pub free_bytes: u64,
    pub melori_clients: Option<u64>,
    pub cloud: Option<String>,
}

#[derive(Clone, Debug, Serialize, Type)]
pub struct StorageMoveResult {
    pub moved_files: u64,
    pub old_in_trash: bool,
    pub old_left_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, Type, tauri_specta::Event)]
pub struct StorageMoveEvent {
    /// check | stop | copy | verify | switch | start | trash | done
    pub stage: String,
    pub done: u64,
    pub total: u64,
}

fn env_override() -> Option<String> {
    std::env::var("MELORI_DATA_DIR")
        .ok()
        .filter(|v| !v.trim().is_empty())
}

/// (directory in use, default directory, overridden by env). The default is the ENGINE's own
/// (`%APPDATA%\melori` …), never the shell's app data dir — that one holds models and history.
fn effective(app: &AppHandle) -> Result<(PathBuf, PathBuf, bool), String> {
    let default = melori_consult::default_engine_data_dir();
    let setting = settings::get_settings(app).consult_data_dir;
    let value = melori_consult::effective_data_dir(&setting, env_override());
    let path = if value.is_empty() {
        default.clone()
    } else {
        PathBuf::from(value)
    };
    Ok((path, default, env_override().is_some()))
}

#[tauri::command]
#[specta::specta]
pub fn storage_status(app: AppHandle) -> Result<StorageStatus, String> {
    let (path, default, overridden) = effective(&app)?;
    let chosen = overridden
        || !settings::get_settings(&app)
            .consult_data_dir
            .trim()
            .is_empty();
    Ok(StorageStatus {
        path: path.to_string_lossy().into_owned(),
        chosen,
        default_path: default.to_string_lossy().into_owned(),
        overridden_by_env: overridden,
    })
}

fn quote_query(value: &str) -> String {
    value.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
        out
    })
}

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| "engine unavailable".to_string())
}

async fn engine_get(engine: &EngineManager, path_and_query: &str) -> Result<String, String> {
    let base = engine
        .url()
        .ok_or_else(|| "engine unavailable".to_string())?;
    let response = http()?
        .get(format!("{}{}", base.trim_end_matches('/'), path_and_query))
        .header("X-Melori-Token", engine.token())
        .send()
        .await
        .map_err(|_| "engine unavailable".to_string())?;
    if !response.status().is_success() {
        return Err("engine request failed".into());
    }
    response
        .text()
        .await
        .map_err(|_| "engine unavailable".to_string())
}

async fn probe_with_engine(engine: &EngineManager, path: &Path) -> Result<StorageProbe, String> {
    let body = engine_get(
        engine,
        &format!(
            "/api/storage/probe?path={}",
            quote_query(&path.to_string_lossy())
        ),
    )
    .await?;
    serde_json::from_str(&body).map_err(|_| "storage probe returned invalid data".into())
}

async fn client_count(engine: &EngineManager) -> Result<u64, String> {
    let body = engine_get(engine, "/api/clients").await?;
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|_| "engine returned invalid data".to_string())?;
    value
        .as_array()
        .map(|list| list.len() as u64)
        .ok_or_else(|| "engine returned invalid data".into())
}

#[tauri::command]
#[specta::specta]
pub async fn storage_probe(
    engine: State<'_, Arc<EngineManager>>,
    path: String,
) -> Result<StorageProbe, String> {
    probe_with_engine(&engine, Path::new(path.trim())).await
}

fn save_setting(app: &AppHandle, path: &Path) {
    let mut value = settings::get_settings(app);
    value.consult_data_dir = path.to_string_lossy().into_owned();
    settings::write_settings(app, value);
}

fn now_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H-%M-%SZ").to_string()
}

/// Send a folder to the OS trash. Not available (or timed out) → Err, the caller names the path.
fn trash_dir(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let escaped = path.to_string_lossy().replace('\'', "''");
        let mut c = std::process::Command::new("powershell.exe");
        c.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "Add-Type -AssemblyName Microsoft.VisualBasic; \
                 [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory('{escaped}', 'OnlyErrorDialogs', 'SendToRecycleBin')"
            ),
        ]);
        c.creation_flags(0x0800_0000);
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let escaped = path
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        let mut c = std::process::Command::new("osascript");
        c.args([
            "-e",
            &format!("tell application \"Finder\" to delete POSIX file \"{escaped}\""),
        ]);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut c = std::process::Command::new("gio");
        c.arg("trash").arg(path);
        c
    };
    let mut child = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| "trash unavailable".to_string())?;
    let deadline = Instant::now() + TRASH_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() && !path.exists() => return Ok(()),
            Ok(Some(_)) => return Err("trash failed".into()),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("trash timed out".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return Err("trash failed".into()),
        }
    }
}

struct LiveSteps {
    app: AppHandle,
    engine: Arc<EngineManager>,
    meeting_active: bool,
}

impl MoveSteps for LiveSteps {
    fn meeting_active(&mut self) -> bool {
        self.meeting_active
    }
    fn probe(&mut self, dir: &Path) -> Result<ProbeInfo, String> {
        let p = tauri::async_runtime::block_on(probe_with_engine(&self.engine, dir))?;
        Ok(ProbeInfo {
            encryption: p.encryption,
            writable: p.writable,
            free_bytes: p.free_bytes,
            melori_clients: p.melori_clients,
            cloud: p.cloud,
        })
    }
    fn client_count(&mut self) -> Result<u64, String> {
        tauri::async_runtime::block_on(client_count(&self.engine))
    }
    fn stop_engine(&mut self) -> Result<(), String> {
        if self.engine.stop_and_wait(ENGINE_STOP_TIMEOUT) {
            Ok(())
        } else {
            Err("engine did not stop".into())
        }
    }
    fn start_engine(&mut self, dir: &Path) -> Result<(), String> {
        self.engine.set_data_dir(dir.to_string_lossy().into_owned());
        self.engine.start();
        if self.engine.wait_ready(ENGINE_READY_TIMEOUT) {
            Ok(())
        } else {
            Err("engine did not start".into())
        }
    }
    fn save_setting(&mut self, dir: &Path) -> Result<(), String> {
        save_setting(&self.app, dir);
        Ok(())
    }
    fn trash(&mut self, dir: &Path) -> Result<(), String> {
        trash_dir(dir)
    }
    fn progress(&mut self, stage: &str, done: u64, total: u64) {
        let _ = self.app.emit(
            "storage-move-event",
            StorageMoveEvent {
                stage: stage.into(),
                done,
                total,
            },
        );
    }
    fn journal(&mut self, dir: &Path, entry: &JournalEntry) {
        if storage_move::append_journal(dir, entry).is_err() {
            log::warn!("storage journal could not be written");
        }
    }
    fn copy(
        &mut self,
        src: &Path,
        staging: &Path,
    ) -> Result<storage_move::CopyReport, storage_move::MoveError> {
        let app = self.app.clone();
        let mut on_progress = move |done: u64, total: u64| {
            let _ = app.emit(
                "storage-move-event",
                StorageMoveEvent {
                    stage: "copy".into(),
                    done,
                    total,
                },
            );
        };
        storage_move::copy_verified(src, staging, &mut on_progress)
    }
}

fn failure_text(f: MoveFailure) -> String {
    match f {
        MoveFailure::Refused(kind) => format!("refused:{kind}"),
        MoveFailure::RolledBack(kind) => format!("rolled_back:{kind}"),
    }
}

/// Keep the current place as the explicit choice (first run: "keep it here"). Any other folder goes
/// through `storage_move` — switching to an empty folder would hide the clients from the list.
#[tauri::command]
#[specta::specta]
pub async fn storage_confirm(
    app: AppHandle,
    engine: State<'_, Arc<EngineManager>>,
    ack_unencrypted: bool,
    ack_cloud: bool,
) -> Result<(), String> {
    let (current, _, overridden) = effective(&app)?;
    if overridden {
        return Err("refused:env_override".into());
    }
    let probe = probe_with_engine(&engine, &current).await?;
    if probe.encryption != "on" && !ack_unencrypted {
        return Err("refused:unencrypted_not_acknowledged".into());
    }
    if probe.cloud.is_some() && !ack_cloud {
        return Err("refused:cloud_not_acknowledged".into());
    }
    save_setting(&app, &current);
    let entry = JournalEntry {
        ts: now_utc(),
        action: "confirm".into(),
        old_dir: current.to_string_lossy().into_owned(),
        new_dir: current.to_string_lossy().into_owned(),
        files: 0,
        bytes: 0,
        encryption: probe.encryption,
        cloud: probe.cloud,
        ack_unencrypted,
        ack_cloud,
        outcome: "ok".into(),
        reason_kind: None,
        old_left_at: None,
    };
    if storage_move::append_journal(&current, &entry).is_err() {
        log::warn!("storage journal could not be written");
    }
    Ok(())
}

/// Move client data to `path` (or, with `use_existing`, switch to the melori data already there).
/// Errors are `refused:<kind>` (nothing touched) or `rolled_back:<kind>` (everything put back).
#[tauri::command]
#[specta::specta]
pub async fn storage_move(
    app: AppHandle,
    engine: State<'_, Arc<EngineManager>>,
    meeting: State<'_, crate::meeting::session::MeetingSession>,
    path: String,
    ack_unencrypted: bool,
    ack_cloud: bool,
    use_existing: bool,
) -> Result<StorageMoveResult, String> {
    let (old, _, overridden) = effective(&app)?;
    if overridden {
        return Err("refused:env_override".into());
    }
    // A fresh install may not have created its data folder yet: an empty one moves fine.
    std::fs::create_dir_all(&old).map_err(|_| "refused:current_unreadable".to_string())?;
    let request = MoveRequest {
        old,
        new: PathBuf::from(path.trim()),
        ack_unencrypted,
        ack_cloud,
        use_existing,
        now_utc: now_utc(),
    };
    let mut steps = LiveSteps {
        app: app.clone(),
        engine: engine.inner().clone(),
        meeting_active: meeting.is_active(),
    };
    tauri::async_runtime::spawn_blocking(move || {
        storage_move::orchestrate(&request, &mut steps)
            .map(|o| StorageMoveResult {
                moved_files: o.moved_files,
                old_in_trash: o.old_in_trash,
                old_left_at: o.old_left_at,
            })
            .map_err(failure_text)
    })
    .await
    .map_err(|_| "rolled_back:task_failed".to_string())?
}
