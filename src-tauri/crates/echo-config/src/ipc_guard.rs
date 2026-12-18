//! Валидация путей/имён, которые приходят из webview по IPC (аудит
//! `docs/audits/2026-10-ipc-security-review.md`). Модель угрозы: контент в
//! webview скомпрометирован и зовёт команды с любыми аргументами — значит,
//! аргумент проверяется здесь, а не «UI же передаёт только хорошее».
//!
//! Единственный модуль крейта с I/O — и то только чтение метаданных
//! (`canonicalize`/`metadata`), без записи. Tauri-free.
use std::path::{Component, Path, PathBuf};

/// Расширения, которые Karaoke-импорт показывает в диалоге
/// (`KaraokeSettings.tsx`, фильтр «Audio»). Всё прочее в asset scope не пускаем.
pub const MEDIA_ASSET_EXTENSIONS: &[&str] = &["mp3", "wav", "m4a", "ogg", "webm"];

/// Путь, который можно отдать `asset_protocol_scope().allow_file`.
///
/// Принимается только абсолютный путь к существующему ОБЫЧНОМУ файлу с
/// медиа-расширением. Проверки идут по канонизированному пути: `..` и симлинки
/// разворачиваются ДО проверки, поэтому `song.mp3 -> ~/.ssh/id_ed25519` отклоняется
/// по расширению цели, а каталог — по типу. Возвращает канонический путь (для
/// логов/тестов); в `allow_file` отдавать ИСХОДНЫЙ путь: на Windows `canonicalize`
/// даёт `\\?\C:\…`, а scope Tauri сравнивает с `dunce`-канонизацией без префикса.
pub fn media_asset_path(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() || raw.contains('\0') {
        return Err("asset path: empty or contains NUL".into());
    }
    let p = Path::new(raw);
    if !p.is_absolute() {
        return Err(format!("asset path must be absolute: {raw}"));
    }
    let canon = p
        .canonicalize()
        .map_err(|e| format!("asset path does not resolve: {raw}: {e}"))?;
    let meta = std::fs::metadata(&canon).map_err(|e| format!("asset path stat: {e}"))?;
    if !meta.is_file() {
        return Err(format!("asset path is not a regular file: {raw}"));
    }
    let ext = canon
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !MEDIA_ASSET_EXTENSIONS.contains(&ext.as_str()) {
        return Err(format!("asset path is not a supported media file: {raw}"));
    }
    Ok(canon)
}

/// Имя файла записи для `recordings_dir.join(name)`: ровно один обычный компонент.
/// `Path::join` с абсолютным аргументом ЗАМЕНЯЕТ базу, а `..` выходит из неё —
/// поэтому разделители, `..`, абсолютные пути и префиксы дисков отклоняются.
pub fn recording_file_name(name: &str) -> Result<&str, String> {
    if name.is_empty() || name.contains(['/', '\\', ':', '\0']) || name.starts_with('.') {
        return Err(format!("invalid recording file name: {name:?}"));
    }
    let mut comps = Path::new(name).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(name),
        _ => Err(format!("invalid recording file name: {name:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Свежий каталог под тест (без tempfile — крейт держим без лишних зависимостей).
    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("echo-ipc-guard-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        // Без `\\?\`: в verbatim-пути Windows не разворачивает `..`, и фикстуры с `..`
        // не существовали бы (а webview такие пути и не шлёт — диалог отдаёт `C:\…`).
        let canon = d.canonicalize().unwrap();
        match canon.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
            Some(plain) => PathBuf::from(plain),
            None => canon,
        }
    }

    #[test]
    fn accepts_picked_audio_file() {
        let d = scratch("ok");
        let f = d.join("Song.MP3");
        fs::write(&f, b"ID3").unwrap();
        assert_eq!(
            media_asset_path(f.to_str().unwrap()).unwrap(),
            f.canonicalize().unwrap()
        );
    }

    // Атаки ниже до правки проходили: `allow_asset_file` проверял только `exists()`.

    #[test]
    fn rejects_absolute_system_file() {
        let sys = if cfg!(windows) {
            r"C:\Windows\System32\drivers\etc\hosts"
        } else {
            "/etc/passwd"
        };
        assert!(
            Path::new(sys).exists(),
            "fixture must exist to be meaningful"
        );
        assert!(media_asset_path(sys).is_err());
    }

    #[test]
    fn rejects_directory() {
        let d = scratch("dir");
        assert!(media_asset_path(d.to_str().unwrap()).is_err());
        // каталог, замаскированный под медиа
        let fake = d.join("album.mp3");
        fs::create_dir_all(&fake).unwrap();
        assert!(media_asset_path(fake.to_str().unwrap()).is_err());
    }

    #[test]
    fn rejects_dotdot_escape_to_non_media() {
        let d = scratch("dotdot");
        let secret = d.join("secret.txt");
        fs::write(&secret, b"token").unwrap();
        fs::create_dir_all(d.join("music")).unwrap();
        let sneaky = format!(
            "{}{sep}music{sep}..{sep}secret.txt",
            d.display(),
            sep = std::path::MAIN_SEPARATOR
        );
        assert!(Path::new(&sneaky).exists());
        assert!(media_asset_path(&sneaky).is_err());
        // `..`, ведущий к медиа, после канонизации — легитимный файл, отдаём канон
        fs::write(d.join("a.wav"), b"RIFF").unwrap();
        let ok = format!(
            "{}{sep}music{sep}..{sep}a.wav",
            d.display(),
            sep = std::path::MAIN_SEPARATOR
        );
        assert_eq!(
            media_asset_path(&ok).unwrap(),
            d.join("a.wav").canonicalize().unwrap()
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_media_named_symlink_to_secret() {
        let d = scratch("symlink");
        let secret = d.join("id_ed25519");
        fs::write(&secret, b"-----BEGIN OPENSSH PRIVATE KEY-----").unwrap();
        let link = d.join("song.mp3");
        std::os::unix::fs::symlink(&secret, &link).unwrap();
        assert!(media_asset_path(link.to_str().unwrap()).is_err());
        // симлинк на каталог тоже
        let dlink = d.join("dir.ogg");
        std::os::unix::fs::symlink(&d, &dlink).unwrap();
        assert!(media_asset_path(dlink.to_str().unwrap()).is_err());
    }

    #[test]
    fn rejects_relative_empty_and_nul() {
        assert!(media_asset_path("").is_err());
        assert!(media_asset_path("song.mp3").is_err());
        assert!(media_asset_path("../song.mp3").is_err());
        assert!(media_asset_path("/tmp/a\0.mp3").is_err());
    }

    #[test]
    fn recording_names_accept_real_shape() {
        assert_eq!(
            recording_file_name("echo-1760000000.wav").unwrap(),
            "echo-1760000000.wav"
        );
    }

    #[test]
    fn recording_names_reject_traversal() {
        // До правки `recordings_dir.join(name)` отдавал наружу любой путь:
        // абсолютный заменял базу, `..` выходил из неё.
        for bad in [
            "",
            ".",
            "..",
            "../settings_store.json",
            "../../etc/passwd",
            "/etc/passwd",
            r"C:\Windows\win.ini",
            "C:win.ini",
            r"..\..\secret",
            "sub/echo.wav",
            ".hidden.wav",
            "a\0.wav",
        ] {
            assert!(recording_file_name(bad).is_err(), "accepted {bad:?}");
        }
    }
}
