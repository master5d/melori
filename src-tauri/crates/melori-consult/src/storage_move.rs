use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub struct MovePlan {
    pub copy: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PlanError {
    Same,
    NewInsideOld,
    OldInsideNew,
    NotEnoughSpace { need: u64, free: u64 },
    NotEmpty,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CopyReport {
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum MoveError {
    Io(String),
    Mismatch { files: u64 },
}

fn io_error(error: io::Error) -> MoveError {
    MoveError::Io(error.kind().to_string())
}

fn normalized_existing(path: &Path) -> io::Result<PathBuf> {
    let mut current = path.to_path_buf();
    let mut suffix = Vec::new();
    while !current.exists() {
        suffix.push(
            current
                .file_name()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid path"))?
                .to_os_string(),
        );
        current = current
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid path"))?
            .to_path_buf();
    }
    let mut result = fs::canonicalize(current)?;
    for part in suffix.iter().rev() {
        result.push(part);
    }
    Ok(result)
}

fn path_is_inside(parent: &Path, child: &Path) -> bool {
    child.starts_with(parent) && child != parent
}

pub fn plan_move(
    old: &Path,
    new: &Path,
    used_bytes: u64,
    free_bytes: u64,
    new_is_empty: bool,
    use_existing: bool,
) -> Result<MovePlan, PlanError> {
    let old = normalized_existing(old).map_err(|_| PlanError::Same)?;
    let new = normalized_existing(new).map_err(|_| PlanError::Same)?;
    if old == new {
        return Err(PlanError::Same);
    }
    if path_is_inside(&old, &new) {
        return Err(PlanError::NewInsideOld);
    }
    if path_is_inside(&new, &old) {
        return Err(PlanError::OldInsideNew);
    }
    if use_existing {
        return Ok(MovePlan { copy: false });
    }
    if !new_is_empty {
        return Err(PlanError::NotEmpty);
    }
    let need = used_bytes.saturating_mul(11).saturating_add(9) / 10;
    if free_bytes < need {
        return Err(PlanError::NotEnoughSpace {
            need,
            free: free_bytes,
        });
    }
    Ok(MovePlan { copy: true })
}

pub fn dir_size(dir: &Path) -> io::Result<(u64, u64)> {
    let mut bytes = 0;
    let mut files = 0;
    if !dir.exists() {
        return Ok((0, 0));
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            let (nested_bytes, nested_files) = dir_size(&path)?;
            bytes += nested_bytes;
            files += nested_files;
        } else if path.is_file() {
            bytes += entry.metadata()?.len();
            files += 1;
        }
    }
    Ok((bytes, files))
}

pub fn cleanup_stale(dir: &Path) -> io::Result<u32> {
    let mut removed = 0;
    if !dir.is_dir() {
        return Ok(removed);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with(".melori-move-")
        {
            let path = entry.path();
            if path.is_dir() {
                fs::remove_dir_all(path)?;
            } else {
                fs::remove_file(path)?;
            }
            removed += 1;
        }
    }
    Ok(removed)
}

pub fn is_empty_for_move(dir: &Path) -> io::Result<bool> {
    if !dir.exists() {
        return Ok(true);
    }
    Ok(fs::read_dir(dir)?.all(|entry| {
        entry
            .map(|e| e.file_name().to_string_lossy().starts_with(".melori-move-"))
            .unwrap_or(false)
    }))
}

fn digest(path: &Path) -> io::Result<(u64, [u8; 32])> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    let mut bytes = 0;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        bytes += read as u64;
        hasher.update(&buffer[..read]);
    }
    Ok((bytes, hasher.finalize().into()))
}

fn copy_tree(
    src: &Path,
    staging: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(), MoveError> {
    fs::create_dir_all(staging).map_err(io_error)?;
    let (total_bytes, total_files) = dir_size(src).map_err(io_error)?;
    let mut done_files = 0;
    let mut stack = vec![src.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in fs::read_dir(&current).map_err(io_error)? {
            let entry = entry.map_err(io_error)?;
            let source = entry.path();
            let relative = source
                .strip_prefix(src)
                .map_err(|_| MoveError::Io("invalid path".into()))?;
            let destination = staging.join(relative);
            if source.is_dir() {
                fs::create_dir_all(&destination).map_err(io_error)?;
                stack.push(source);
            } else if source.is_file() {
                if let Some(parent) = destination.parent() {
                    fs::create_dir_all(parent).map_err(io_error)?;
                }
                fs::copy(&source, &destination).map_err(io_error)?;
                done_files += 1;
                on_progress(done_files, total_files);
            }
        }
    }
    let _ = total_bytes;
    Ok(())
}

fn verify(src: &Path, staging: &Path) -> Result<CopyReport, MoveError> {
    let (source_bytes, source_files) = dir_size(src).map_err(io_error)?;
    let (staged_bytes, staged_files) = dir_size(staging).map_err(io_error)?;
    if source_files != staged_files || source_bytes != staged_bytes {
        return Err(MoveError::Mismatch {
            files: source_files.max(staged_files),
        });
    }
    let mut stack = vec![src.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in fs::read_dir(&current).map_err(io_error)? {
            let entry = entry.map_err(io_error)?;
            let source = entry.path();
            let relative = source
                .strip_prefix(src)
                .map_err(|_| MoveError::Io("invalid path".into()))?;
            let staged = staging.join(relative);
            if source.is_dir() {
                stack.push(source);
            } else if source.is_file() {
                let source_digest = digest(&source).map_err(io_error)?;
                let staged_digest = digest(&staged).map_err(io_error)?;
                if source_digest != staged_digest {
                    return Err(MoveError::Mismatch { files: 1 });
                }
            }
        }
    }
    Ok(CopyReport {
        files: source_files,
        bytes: source_bytes,
    })
}

fn copy_verified_inner(
    src: &Path,
    staging: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
    after_copy: Option<&mut dyn FnMut(&Path)>,
) -> Result<CopyReport, MoveError> {
    let result = (|| {
        copy_tree(src, staging, on_progress)?;
        if let Some(hook) = after_copy {
            hook(staging);
        }
        verify(src, staging)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(staging);
    }
    result
}

pub fn copy_verified(
    src: &Path,
    staging: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<CopyReport, MoveError> {
    copy_verified_inner(src, staging, on_progress, None)
}

#[cfg(test)]
fn copy_verified_with_hook(
    src: &Path,
    staging: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
    hook: &mut dyn FnMut(&Path),
) -> Result<CopyReport, MoveError> {
    copy_verified_inner(src, staging, on_progress, Some(hook))
}

pub fn finalize(staging: &Path, dest: &Path) -> Result<(), MoveError> {
    fs::create_dir_all(dest).map_err(io_error)?;
    let entries = fs::read_dir(staging).map_err(io_error)?;
    for entry in entries {
        let entry = entry.map_err(io_error)?;
        fs::rename(entry.path(), dest.join(entry.file_name())).map_err(io_error)?;
    }
    fs::remove_dir(staging).map_err(io_error)
}

pub fn staging_name(now_utc: &str) -> String {
    format!(".melori-move-{now_utc}")
}

/// Like `finalize`, but on failure hands back what already reached `dest`, so the caller can
/// undo exactly that (the destination was empty before the move — checked by `plan_move`).
fn finalize_tracked(staging: &Path, dest: &Path) -> Result<(), (MoveError, Vec<PathBuf>)> {
    let mut moved = Vec::new();
    let fail = |e: io::Error, moved: Vec<PathBuf>| (io_error(e), moved);
    if let Err(e) = fs::create_dir_all(dest) {
        return Err(fail(e, moved));
    }
    let entries = match fs::read_dir(staging) {
        Ok(entries) => entries,
        Err(e) => return Err(fail(e, moved)),
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => return Err(fail(e, moved)),
        };
        let target = dest.join(entry.file_name());
        if let Err(e) = fs::rename(entry.path(), &target) {
            return Err(fail(e, moved));
        }
        moved.push(target);
    }
    fs::remove_dir(staging).map_err(|e| fail(e, moved))
}

fn remove_entries(entries: &[PathBuf]) {
    for path in entries {
        if path.is_dir() {
            let _ = fs::remove_dir_all(path);
        } else {
            let _ = fs::remove_file(path);
        }
    }
}

fn top_level_entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default()
}

/// Folder facts from the engine's `GET /api/storage/probe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeInfo {
    pub encryption: String,
    pub writable: bool,
    pub free_bytes: u64,
    pub melori_clients: Option<u64>,
    pub cloud: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MoveRequest {
    pub old: PathBuf,
    pub new: PathBuf,
    pub ack_unencrypted: bool,
    pub ack_cloud: bool,
    /// The practitioner chose "use the data already there" (no copy).
    pub use_existing: bool,
    /// UTC stamp for the staging folder and the journal, e.g. `2026-10-01T12-00-00Z`.
    pub now_utc: String,
}

/// One line of `<data dir>/storage-log.jsonl` (HIPAA audit of storage changes). Holds the data
/// directories themselves — never anything inside `clients/`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct JournalEntry {
    pub ts: String,
    pub action: String,
    pub old_dir: String,
    pub new_dir: String,
    pub files: u64,
    pub bytes: u64,
    pub encryption: String,
    pub cloud: Option<String>,
    pub ack_unencrypted: bool,
    pub ack_cloud: bool,
    pub outcome: String,
    pub reason_kind: Option<String>,
    pub old_left_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveOutcome {
    pub moved_files: u64,
    pub old_in_trash: bool,
    pub old_left_at: Option<String>,
}

/// `refused` — nothing was touched; `rolled_back` — the move started and was undone, all data is
/// where it was. `kind` is a short machine reason for the UI and the journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveFailure {
    Refused(String),
    RolledBack(String),
}

/// Side effects the orchestrator needs; the shell implements them on the live app, tests fake them.
pub trait MoveSteps {
    fn meeting_active(&mut self) -> bool;
    fn probe(&mut self, dir: &Path) -> Result<ProbeInfo, String>;
    /// Clients the running engine sees in its current data directory.
    fn client_count(&mut self) -> Result<u64, String>;
    fn stop_engine(&mut self) -> Result<(), String>;
    /// Point the engine at `dir`, start it and wait for health.
    fn start_engine(&mut self, dir: &Path) -> Result<(), String>;
    fn save_setting(&mut self, dir: &Path) -> Result<(), String>;
    fn trash(&mut self, dir: &Path) -> Result<(), String>;
    fn progress(&mut self, stage: &str, done: u64, total: u64);
    fn journal(&mut self, dir: &Path, entry: &JournalEntry);
    fn copy(&mut self, src: &Path, staging: &Path) -> Result<CopyReport, MoveError> {
        let mut noop = |_: u64, _: u64| {};
        copy_verified(src, staging, &mut noop)
    }
    fn finalize(&mut self, staging: &Path, dest: &Path) -> Result<(), (MoveError, Vec<PathBuf>)> {
        finalize_tracked(staging, dest)
    }
}

/// Append one journal line; the journal is only ever appended to.
pub fn append_journal(dir: &Path, entry: &JournalEntry) -> io::Result<()> {
    use std::io::Write;
    fs::create_dir_all(dir)?;
    let line = serde_json::to_string(entry).map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("storage-log.jsonl"))?;
    writeln!(file, "{line}")
}

fn plan_kind(e: &PlanError) -> &'static str {
    match e {
        PlanError::Same => "same_folder",
        PlanError::NewInsideOld => "new_inside_old",
        PlanError::OldInsideNew => "old_inside_new",
        PlanError::NotEnoughSpace { .. } => "not_enough_space",
        PlanError::NotEmpty => "not_empty",
    }
}

/// The whole storage change, in the order of spec 2026-10-01 § 3: checks → stop engine → copy to
/// staging + sha256 verification → finalize → switch the setting → start on the new place and
/// compare the client count → old place to the trash. Every failure after the engine stopped puts
/// everything back: setting old, new place emptied of what we put there, engine on the old place.
pub fn orchestrate(
    req: &MoveRequest,
    steps: &mut dyn MoveSteps,
) -> Result<MoveOutcome, MoveFailure> {
    let refuse = |k: &str| Err(MoveFailure::Refused(k.to_string()));
    if steps.meeting_active() {
        return refuse("meeting_active");
    }
    let probe = match steps.probe(&req.new) {
        Ok(p) => p,
        Err(_) => return refuse("probe_failed"),
    };
    if !probe.writable {
        return refuse("not_writable");
    }
    if probe.encryption != "on" && !req.ack_unencrypted {
        return refuse("unencrypted_not_acknowledged");
    }
    if probe.cloud.is_some() && !req.ack_cloud {
        return refuse("cloud_not_acknowledged");
    }
    if req.use_existing && !probe.melori_clients.is_some_and(|n| n > 0) {
        return refuse("no_existing_data");
    }
    let _ = cleanup_stale(&req.new);
    let (used, files) = match dir_size(&req.old) {
        Ok(v) => v,
        Err(_) => return refuse("current_unreadable"),
    };
    let empty = match is_empty_for_move(&req.new) {
        Ok(v) => v,
        Err(_) => return refuse("new_unreadable"),
    };
    let plan = match plan_move(
        &req.old,
        &req.new,
        used,
        probe.free_bytes,
        empty,
        req.use_existing,
    ) {
        Ok(plan) => plan,
        Err(e) => return refuse(plan_kind(&e)),
    };
    let entry = |action: &str,
                 outcome: &str,
                 reason: Option<&str>,
                 files: u64,
                 bytes: u64,
                 left: Option<String>| JournalEntry {
        ts: req.now_utc.clone(),
        action: action.into(),
        old_dir: req.old.to_string_lossy().into_owned(),
        new_dir: req.new.to_string_lossy().into_owned(),
        files,
        bytes,
        encryption: probe.encryption.clone(),
        cloud: probe.cloud.clone(),
        ack_unencrypted: req.ack_unencrypted,
        ack_cloud: req.ack_cloud,
        outcome: outcome.into(),
        reason_kind: reason.map(str::to_string),
        old_left_at: left,
    };
    let before = match steps.client_count() {
        Ok(n) => n,
        Err(_) => return refuse("engine_unavailable"),
    };
    steps.progress("stop", 0, files);
    if steps.stop_engine().is_err() {
        let _ = steps.start_engine(&req.old);
        return refuse("engine_did_not_stop");
    }

    if !plan.copy {
        // "Use the data already there": no copy, the current data stays where it is.
        let back = |steps: &mut dyn MoveSteps, kind: &str| {
            let _ = steps.save_setting(&req.old);
            let _ = steps.start_engine(&req.old);
            steps.journal(
                &req.old,
                &entry("use_existing", "rolled_back", Some(kind), 0, 0, None),
            );
            Err(MoveFailure::RolledBack(kind.to_string()))
        };
        if steps.save_setting(&req.new).is_err() {
            return back(steps, "setting_not_saved");
        }
        if steps.start_engine(&req.new).is_err() {
            return back(steps, "engine_did_not_start");
        }
        let left = Some(req.old.to_string_lossy().into_owned());
        steps.journal(
            &req.new,
            &entry("use_existing", "ok", None, 0, 0, left.clone()),
        );
        steps.progress("done", 0, 0);
        return Ok(MoveOutcome {
            moved_files: 0,
            old_in_trash: false,
            old_left_at: left,
        });
    }

    let staging = req.new.join(staging_name(&req.now_utc));
    steps.progress("copy", 0, files);
    let report = match steps.copy(&req.old, &staging) {
        Ok(r) => r,
        Err(e) => {
            let _ = fs::remove_dir_all(&staging);
            let kind = if matches!(e, MoveError::Mismatch { .. }) {
                "verify_mismatch"
            } else {
                "copy_failed"
            };
            let _ = steps.start_engine(&req.old);
            steps.journal(
                &req.old,
                &entry("move", "rolled_back", Some(kind), files, used, None),
            );
            return Err(MoveFailure::RolledBack(kind.into()));
        }
    };
    steps.progress("verify", report.files, report.files);
    // Everything that lands in `new` from here on is ours (it was empty) — undo removes exactly that.
    let undo_new = |moved: &[PathBuf]| {
        remove_entries(moved);
        let _ = fs::remove_dir_all(&staging);
    };
    if let Err((_, moved)) = steps.finalize(&staging, &req.new) {
        undo_new(&moved);
        let _ = steps.start_engine(&req.old);
        steps.journal(
            &req.old,
            &entry(
                "move",
                "rolled_back",
                Some("finalize_failed"),
                report.files,
                report.bytes,
                None,
            ),
        );
        return Err(MoveFailure::RolledBack("finalize_failed".into()));
    }
    let placed = top_level_entries(&req.new);
    let back = |steps: &mut dyn MoveSteps, kind: &str| {
        let _ = steps.stop_engine();
        undo_new(&placed);
        let _ = steps.save_setting(&req.old);
        let _ = steps.start_engine(&req.old);
        steps.journal(
            &req.old,
            &entry(
                "move",
                "rolled_back",
                Some(kind),
                report.files,
                report.bytes,
                None,
            ),
        );
        Err(MoveFailure::RolledBack(kind.to_string()))
    };
    steps.progress("switch", report.files, report.files);
    if steps.save_setting(&req.new).is_err() {
        return back(steps, "setting_not_saved");
    }
    steps.progress("start", report.files, report.files);
    if steps.start_engine(&req.new).is_err() {
        return back(steps, "engine_did_not_start");
    }
    match steps.client_count() {
        Ok(after) if after == before => {}
        Ok(_) => return back(steps, "client_count_mismatch"),
        Err(_) => return back(steps, "engine_did_not_start"),
    }
    steps.progress("trash", report.files, report.files);
    let (in_trash, left) = match steps.trash(&req.old) {
        Ok(()) => (true, None),
        Err(_) => (false, Some(req.old.to_string_lossy().into_owned())),
    };
    steps.journal(
        &req.new,
        &entry("move", "ok", None, report.files, report.bytes, left.clone()),
    );
    steps.progress("done", report.files, report.files);
    Ok(MoveOutcome {
        moved_files: report.files,
        old_in_trash: in_trash,
        old_left_at: left,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("melori-storage-{label}-{stamp}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn plan_move_rejects_overlap_and_space_and_accepts_existing() {
        let root = temp_dir("plan");
        let old = root.join("old");
        let new = root.join("new");
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&new).unwrap();
        assert_eq!(
            plan_move(&old, &old, 0, 0, true, false),
            Err(PlanError::Same)
        );
        assert_eq!(
            plan_move(&old, &old.join("clients"), 0, 0, true, false),
            Err(PlanError::NewInsideOld)
        );
        assert_eq!(
            plan_move(&old.join("x"), &old, 0, 0, true, false),
            Err(PlanError::OldInsideNew)
        );
        assert_eq!(
            plan_move(&old, &new, 100, 109, true, false),
            Err(PlanError::NotEnoughSpace {
                need: 110,
                free: 109
            })
        );
        assert_eq!(
            plan_move(&old, &new, 0, 0, false, false),
            Err(PlanError::NotEmpty)
        );
        assert_eq!(
            plan_move(&old, &new, 100, 0, false, true),
            Ok(MovePlan { copy: false })
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn copy_verified_handles_unicode_and_finalize() {
        let root = temp_dir("copy");
        let src = root.join("old");
        let staging = root.join(staging_name("now"));
        fs::create_dir_all(src.join("clients/anna/sessions/s1")).unwrap();
        fs::create_dir_all(src.join("clients/Данные клиента")).unwrap();
        fs::create_dir_all(src.join("templates")).unwrap();
        fs::write(src.join("clients/anna/sessions/s1/meta.json"), b"meta").unwrap();
        fs::write(src.join("templates/t.json"), b"template").unwrap();
        fs::write(src.join("clients/Данные клиента/заметка.md"), b"note").unwrap();
        let mut progress = Vec::new();
        let report = copy_verified(&src, &staging, &mut |done, total| {
            progress.push((done, total))
        })
        .unwrap();
        assert_eq!(
            report,
            CopyReport {
                files: 3,
                bytes: 16
            }
        );
        assert_eq!(progress.last(), Some(&(3, 3)));
        finalize(&staging, &root.join("new")).unwrap();
        assert!(!staging.exists());
        assert_eq!(
            fs::read(root.join("new/clients/Данные клиента/заметка.md")).unwrap(),
            b"note"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn copy_verified_removes_staging_on_mismatch() {
        let root = temp_dir("mismatch");
        let src = root.join("old");
        let staging = root.join(staging_name("now"));
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("one"), b"source").unwrap();
        let result = copy_verified_with_hook(&src, &staging, &mut |_, _| {}, &mut |path| {
            fs::write(path.join("one"), b"changed").unwrap();
        });
        assert_eq!(result, Err(MoveError::Mismatch { files: 1 }));
        assert!(!staging.exists());
        assert_eq!(fs::read(src.join("one")).unwrap(), b"source");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn cleanup_stale_and_empty_for_move() {
        let root = temp_dir("stale");
        fs::create_dir_all(root.join(".melori-move-old")).unwrap();
        fs::write(root.join(".melori-move-file"), b"x").unwrap();
        assert!(is_empty_for_move(&root).unwrap());
        assert_eq!(cleanup_stale(&root).unwrap(), 2);
        assert!(is_empty_for_move(&root).unwrap());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn staging_name_is_stable() {
        assert_eq!(
            staging_name("2026-10-01T00-00-00Z"),
            ".melori-move-2026-10-01T00-00-00Z"
        );
    }
}

#[cfg(test)]
mod orchestrate_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("melori-orch-{label}-{stamp}"));
        fs::create_dir_all(&p).unwrap();
        p
    }

    /// A data directory with one synthetic client whose name must never reach the journal.
    fn data_dir(label: &str) -> PathBuf {
        let d = temp(label);
        let s = d
            .join("clients")
            .join("Анна-Тест")
            .join("sessions")
            .join("s1");
        fs::create_dir_all(&s).unwrap();
        fs::write(s.join("meta.json"), b"{\"date\":\"2024-03-14\"}").unwrap();
        fs::create_dir_all(d.join("templates")).unwrap();
        fs::write(d.join("templates").join("t.json"), b"{}").unwrap();
        d
    }

    #[derive(Default)]
    struct Fake {
        log: Vec<String>,
        meeting: bool,
        encryption: String,
        cloud: Option<String>,
        melori_clients: Option<u64>,
        counts: Vec<u64>,
        start_fails_for: Option<PathBuf>,
        trash_fails: bool,
        corrupt_copy: bool,
        finalize_fails_after_first: bool,
        setting: Option<PathBuf>,
        journals: Vec<(PathBuf, JournalEntry)>,
    }

    impl Fake {
        fn new() -> Self {
            Fake {
                encryption: "on".into(),
                counts: vec![1, 1],
                ..Default::default()
            }
        }
    }

    fn short(dir: &Path) -> String {
        dir.file_name().unwrap().to_string_lossy().into_owned()
    }

    impl MoveSteps for Fake {
        fn meeting_active(&mut self) -> bool {
            self.meeting
        }
        fn probe(&mut self, _dir: &Path) -> Result<ProbeInfo, String> {
            self.log.push("probe".into());
            Ok(ProbeInfo {
                encryption: self.encryption.clone(),
                writable: true,
                free_bytes: u64::MAX / 2,
                melori_clients: self.melori_clients,
                cloud: self.cloud.clone(),
            })
        }
        fn client_count(&mut self) -> Result<u64, String> {
            self.log.push("count".into());
            Ok(if self.counts.is_empty() {
                0
            } else {
                self.counts.remove(0)
            })
        }
        fn stop_engine(&mut self) -> Result<(), String> {
            self.log.push("stop".into());
            Ok(())
        }
        fn start_engine(&mut self, dir: &Path) -> Result<(), String> {
            self.log.push(format!("start:{}", short(dir)));
            if self.start_fails_for.as_deref() == Some(dir) {
                Err("down".into())
            } else {
                Ok(())
            }
        }
        fn save_setting(&mut self, dir: &Path) -> Result<(), String> {
            self.log.push(format!("setting:{}", short(dir)));
            self.setting = Some(dir.to_path_buf());
            Ok(())
        }
        fn trash(&mut self, _dir: &Path) -> Result<(), String> {
            self.log.push("trash".into());
            if self.trash_fails {
                Err("busy".into())
            } else {
                Ok(())
            }
        }
        fn progress(&mut self, _stage: &str, _done: u64, _total: u64) {}
        fn journal(&mut self, dir: &Path, entry: &JournalEntry) {
            self.journals.push((dir.to_path_buf(), entry.clone()));
        }
        fn copy(&mut self, src: &Path, staging: &Path) -> Result<CopyReport, MoveError> {
            let mut noop = |_: u64, _: u64| {};
            if self.corrupt_copy {
                let mut hook = |s: &Path| {
                    fs::write(s.join("templates").join("t.json"), b"tampered").unwrap();
                };
                copy_verified_with_hook(src, staging, &mut noop, &mut hook)
            } else {
                copy_verified(src, staging, &mut noop)
            }
        }
        fn finalize(
            &mut self,
            staging: &Path,
            dest: &Path,
        ) -> Result<(), (MoveError, Vec<PathBuf>)> {
            if !self.finalize_fails_after_first {
                return finalize_tracked(staging, dest);
            }
            let first = fs::read_dir(staging).unwrap().next().unwrap().unwrap();
            let target = dest.join(first.file_name());
            fs::rename(first.path(), &target).unwrap();
            Err((MoveError::Io("simulated".into()), vec![target]))
        }
    }

    fn req(old: &Path, new: &Path) -> MoveRequest {
        MoveRequest {
            old: old.into(),
            new: new.into(),
            ack_unencrypted: false,
            ack_cloud: false,
            use_existing: false,
            now_utc: "2026-10-01T12-00-00Z".into(),
        }
    }

    fn files_under(dir: &Path) -> u64 {
        dir_size(dir).map(|(_, f)| f).unwrap_or(0)
    }

    fn assert_journal_has_no_client_names(fake: &Fake) {
        for (_, e) in &fake.journals {
            assert!(!serde_json::to_string(e).unwrap().contains("Анна-Тест"));
        }
    }

    fn assert_rolled_back(fake: &Fake, old: &Path, new: &Path) {
        assert_eq!(files_under(old), 2, "old data intact");
        assert_eq!(files_under(new), 0, "nothing of ours left in the new place");
        assert!(
            top_level_entries(new).is_empty(),
            "no staging or tails left: {:?}",
            top_level_entries(new)
        );
        assert_ne!(
            fake.setting.as_deref(),
            Some(new),
            "setting not on the new place"
        );
        assert_eq!(fake.log.last().unwrap(), &format!("start:{}", short(old)));
        assert!(!fake.log.contains(&"trash".to_string()));
        let (dir, e) = fake.journals.last().unwrap();
        assert_eq!(dir, old);
        assert_eq!(e.outcome, "rolled_back");
        assert_journal_has_no_client_names(fake);
    }

    #[test]
    fn meeting_refuses_before_anything() {
        let (old, new) = (data_dir("m-old"), temp("m-new"));
        let mut f = Fake::new();
        f.meeting = true;
        assert_eq!(
            orchestrate(&req(&old, &new), &mut f),
            Err(MoveFailure::Refused("meeting_active".into()))
        );
        assert!(f.log.is_empty());
    }

    #[test]
    fn unencrypted_and_cloud_need_their_own_acknowledgement() {
        let (old, new) = (data_dir("a-old"), temp("a-new"));
        let cases = [
            ("off", None, false, false, "unencrypted_not_acknowledged"),
            (
                "unknown",
                None,
                false,
                false,
                "unencrypted_not_acknowledged",
            ),
            (
                "on",
                Some("onedrive"),
                false,
                false,
                "cloud_not_acknowledged",
            ),
            (
                "off",
                Some("dropbox"),
                true,
                false,
                "cloud_not_acknowledged",
            ),
        ];
        for (enc, cloud, ack_u, ack_c, kind) in cases {
            let mut f = Fake::new();
            f.encryption = enc.into();
            f.cloud = cloud.map(str::to_string);
            let mut r = req(&old, &new);
            r.ack_unencrypted = ack_u;
            r.ack_cloud = ack_c;
            assert_eq!(
                orchestrate(&r, &mut f),
                Err(MoveFailure::Refused(kind.into()))
            );
            assert!(!f.log.contains(&"stop".to_string()));
            assert!(f.journals.is_empty());
        }
    }

    #[test]
    fn folder_with_clients_needs_use_existing() {
        let (old, new) = (data_dir("e-old"), data_dir("e-new"));
        let mut f = Fake::new();
        f.melori_clients = Some(1);
        assert_eq!(
            orchestrate(&req(&old, &new), &mut f),
            Err(MoveFailure::Refused("not_empty".into()))
        );
        assert!(!f.log.contains(&"stop".to_string()));
    }

    #[test]
    fn success_moves_switches_starts_counts_then_trashes_and_journals_in_new() {
        let (old, new) = (data_dir("s-old"), temp("s-new"));
        let mut f = Fake::new();
        let out = orchestrate(&req(&old, &new), &mut f).unwrap();
        assert_eq!(
            out,
            MoveOutcome {
                moved_files: 2,
                old_in_trash: true,
                old_left_at: None
            }
        );
        let tail: Vec<_> = f.log.iter().skip_while(|s| *s != "stop").cloned().collect();
        assert_eq!(
            tail,
            vec![
                "stop".to_string(),
                format!("setting:{}", short(&new)),
                format!("start:{}", short(&new)),
                "count".into(),
                "trash".into()
            ]
        );
        assert_eq!(files_under(&new), 2);
        assert!(new
            .join("clients")
            .join("Анна-Тест")
            .join("sessions")
            .join("s1")
            .join("meta.json")
            .exists());
        assert!(top_level_entries(&new)
            .iter()
            .all(|p| !short(p).starts_with(".melori-move-")));
        let (dir, e) = f.journals.last().unwrap();
        assert_eq!(dir, &new);
        assert_eq!(
            (e.outcome.as_str(), e.files, e.action.as_str()),
            ("ok", 2, "move")
        );
        assert_journal_has_no_client_names(&f);
    }

    #[test]
    fn verify_mismatch_rolls_back() {
        let (old, new) = (data_dir("v-old"), temp("v-new"));
        let mut f = Fake::new();
        f.corrupt_copy = true;
        assert_eq!(
            orchestrate(&req(&old, &new), &mut f),
            Err(MoveFailure::RolledBack("verify_mismatch".into()))
        );
        assert_rolled_back(&f, &old, &new);
    }

    #[test]
    fn finalize_failure_midway_rolls_back_what_was_placed() {
        let (old, new) = (data_dir("f-old"), temp("f-new"));
        let mut f = Fake::new();
        f.finalize_fails_after_first = true;
        assert_eq!(
            orchestrate(&req(&old, &new), &mut f),
            Err(MoveFailure::RolledBack("finalize_failed".into()))
        );
        assert_rolled_back(&f, &old, &new);
    }

    #[test]
    fn engine_not_starting_on_new_place_rolls_back() {
        let (old, new) = (data_dir("n-old"), temp("n-new"));
        let mut f = Fake::new();
        f.start_fails_for = Some(new.clone());
        assert_eq!(
            orchestrate(&req(&old, &new), &mut f),
            Err(MoveFailure::RolledBack("engine_did_not_start".into()))
        );
        assert_rolled_back(&f, &old, &new);
        assert_eq!(f.setting.as_deref(), Some(old.as_path()));
    }

    #[test]
    fn client_count_mismatch_rolls_back() {
        let (old, new) = (data_dir("c-old"), temp("c-new"));
        let mut f = Fake::new();
        f.counts = vec![1, 0];
        assert_eq!(
            orchestrate(&req(&old, &new), &mut f),
            Err(MoveFailure::RolledBack("client_count_mismatch".into()))
        );
        assert_rolled_back(&f, &old, &new);
    }

    #[test]
    fn trash_failure_is_still_success_and_names_the_old_copy() {
        let (old, new) = (data_dir("t-old"), temp("t-new"));
        let mut f = Fake::new();
        f.trash_fails = true;
        let out = orchestrate(&req(&old, &new), &mut f).unwrap();
        assert!(!out.old_in_trash);
        let left = old.to_string_lossy().into_owned();
        assert_eq!(out.old_left_at.as_deref(), Some(left.as_str()));
        assert_eq!(f.journals.last().unwrap().1.old_left_at, out.old_left_at);
    }

    #[test]
    fn use_existing_switches_without_copy_and_keeps_old() {
        let (old, new) = (data_dir("u-old"), data_dir("u-new"));
        let mut f = Fake::new();
        f.melori_clients = Some(1);
        let mut r = req(&old, &new);
        r.use_existing = true;
        let out = orchestrate(&r, &mut f).unwrap();
        assert_eq!(out.moved_files, 0);
        assert_eq!(files_under(&old), 2);
        assert_eq!(f.setting.as_deref(), Some(new.as_path()));
        assert!(!f.log.contains(&"trash".to_string()));
        assert_eq!(f.journals.last().unwrap().1.action, "use_existing");
    }

    #[test]
    fn use_existing_on_an_empty_folder_is_refused() {
        let (old, new) = (data_dir("x-old"), temp("x-new"));
        let mut f = Fake::new();
        let mut r = req(&old, &new);
        r.use_existing = true;
        assert_eq!(
            orchestrate(&r, &mut f),
            Err(MoveFailure::Refused("no_existing_data".into()))
        );
    }

    #[test]
    fn journal_is_append_only() {
        let dir = temp("j");
        let mut e = JournalEntry {
            ts: "1".into(),
            action: "move".into(),
            old_dir: "a".into(),
            new_dir: "b".into(),
            files: 1,
            bytes: 2,
            encryption: "on".into(),
            cloud: None,
            ack_unencrypted: false,
            ack_cloud: false,
            outcome: "ok".into(),
            reason_kind: None,
            old_left_at: None,
        };
        append_journal(&dir, &e).unwrap();
        e.ts = "2".into();
        append_journal(&dir, &e).unwrap();
        let text = fs::read_to_string(dir.join("storage-log.jsonl")).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"ts\":\"1\"") && lines[1].contains("\"ts\":\"2\""));
    }
}
