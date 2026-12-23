use melori_consult::media::parse_creation_time;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, UNIX_EPOCH};

fn no_window_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

/// ffprobe ships beside ffmpeg; use the one the transcription pipeline found.
fn ffprobe_beside(ffmpeg: &str) -> String {
    let path = PathBuf::from(ffmpeg);
    if path.parent().map_or(true, |dir| dir.as_os_str().is_empty()) {
        return "ffprobe".into();
    }
    let name = if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    };
    path.with_file_name(name).to_string_lossy().into_owned()
}

#[tauri::command]
#[specta::specta]
pub async fn media_created_at(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ffprobe = ffprobe_beside(&crate::file_transcription::find_ffmpeg()?);
        let mut child = no_window_command(&ffprobe)
            .args([
                "-v",
                "error",
                "-show_entries",
                "format_tags=creation_time",
                "-of",
                "default=noprint_wrappers=1:nokey=0",
                &path,
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if child.try_wait().ok()?.is_some() {
                let mut stdout = child.stdout.take()?;
                let mut output = String::new();
                stdout.read_to_string(&mut output).ok()?;
                return parse_creation_time(&output);
            }
            if std::time::Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
#[specta::specta]
pub async fn file_mtime_ms(path: String) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let modified = std::fs::metadata(PathBuf::from(path))
            .map_err(|error| error.to_string())?
            .modified()
            .map_err(|error| error.to_string())?;
        modified
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())
            .map(|duration| duration.as_millis() as u64)
    })
    .await
    .map_err(|error| format!("task join error: {error}"))?
}

#[tauri::command]
#[specta::specta]
pub async fn file_sha256(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut file = std::fs::File::open(path).map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 1024 * 1024];
        loop {
            let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
        Ok(format!("{:x}", hasher.finalize()))
    })
    .await
    .map_err(|error| format!("task join error: {error}"))?
}
