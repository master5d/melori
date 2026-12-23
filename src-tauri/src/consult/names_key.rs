use crate::consult::engine::EngineManager;
use melori_consult::names_key as crypto;
use serde::Serialize;
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, State};

#[derive(Clone, Debug, Serialize, Type)]
pub struct NamesKeyStatus {
    pub ok: bool,
    pub weak_store: bool,
}

fn store_path(app: &AppHandle) -> Result<PathBuf, String> {
    #[cfg(windows)]
    return crate::portable::app_data_dir(app)
        .map(|p| p.join("names-key.dpapi"))
        .map_err(|e| e.to_string());
    #[cfg(target_os = "macos")]
    return Ok(PathBuf::new());
    #[cfg(not(any(windows, target_os = "macos")))]
    return app
        .path()
        .app_config_dir()
        .map(|p| p.join("melori").join("names-key"))
        .map_err(|e| e.to_string());
}

#[cfg(windows)]
fn protect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            ptr::null(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            0,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("DPAPI protect failed".into());
    }
    let result =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        LocalFree(output.pbData as *mut _);
    }
    Ok(result)
}

#[cfg(windows)]
fn unprotect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            0,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("DPAPI unprotect failed".into());
    }
    let result =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        LocalFree(output.pbData as *mut _);
    }
    Ok(result)
}

#[cfg(not(windows))]
fn protect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    Ok(bytes.to_vec())
}
#[cfg(not(windows))]
fn unprotect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    Ok(bytes.to_vec())
}

/// Why the key could not be read. Only `Missing` may lead to a new key: overwriting an
/// existing-but-unreadable key (DPAPI hiccup, profile change) would lock every name map forever.
enum ReadError {
    Missing,
    Unreadable(String),
}

fn read_key(app: &AppHandle) -> Result<[u8; 32], String> {
    read_key_checked(app).map_err(|e| match e {
        ReadError::Missing => "names key missing".to_string(),
        ReadError::Unreadable(why) => why,
    })
}

fn read_key_checked(app: &AppHandle) -> Result<[u8; 32], ReadError> {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
        let raw = security_framework::passwords::get_generic_password("melori", "names-key")
            .map_err(|e| {
                if e.code() == ERR_SEC_ITEM_NOT_FOUND {
                    ReadError::Missing
                } else {
                    ReadError::Unreadable("names key unavailable".into())
                }
            })?;
        if raw.len() != 32 {
            return Err(ReadError::Unreadable("names key invalid".into()));
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&raw);
        return Ok(key);
    }
    let path = store_path(app).map_err(ReadError::Unreadable)?;
    let blob = match std::fs::read(&path) {
        Ok(blob) => blob,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(ReadError::Missing),
        Err(_) => return Err(ReadError::Unreadable("names key unavailable".into())),
    };
    let raw = unprotect(&blob).map_err(ReadError::Unreadable)?;
    if raw.len() != 32 {
        return Err(ReadError::Unreadable("names key invalid".into()));
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&raw);
    Ok(key)
}

fn write_key(app: &AppHandle, key: &[u8; 32]) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        security_framework::passwords::set_generic_password("melori", "names-key", key)
            .map_err(|_| "keychain write failed".to_string())?;
        return Ok(());
    }
    let path = store_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| "names key directory unavailable")?;
    }
    let blob = protect(key)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, blob).map_err(|_| "names key write failed")?;
    std::fs::rename(tmp, &path).map_err(|_| "names key finalize failed")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .map_err(|_| "names key permissions failed")?;
    }
    Ok(())
}

/// The key, created on first use only. An existing key that cannot be read is an error and is
/// left untouched — the engine then refuses cloud requests (503) instead of losing the maps.
pub fn load_or_create(app: &AppHandle) -> Result<[u8; 32], String> {
    match read_key_checked(app) {
        Ok(key) => Ok(key),
        Err(ReadError::Missing) => {
            let key = crypto::generate();
            write_key(app, &key)?;
            Ok(key)
        }
        Err(ReadError::Unreadable(why)) => Err(why),
    }
}

#[tauri::command]
#[specta::specta]
pub fn names_key_status(app: AppHandle) -> NamesKeyStatus {
    NamesKeyStatus {
        ok: read_key(&app).is_ok(),
        weak_store: cfg!(not(any(windows, target_os = "macos"))),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn names_key_export(
    app: AppHandle,
    password: String,
    path: String,
) -> Result<(), String> {
    let key = load_or_create(&app)?;
    let blob = crypto::export(&key, &password);
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::write(Path::new(&path), blob).map_err(|_| "key export failed".to_string())
    })
    .await
    .map_err(|_| "key export failed".to_string())??;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn names_key_import(
    app: AppHandle,
    engine: State<'_, Arc<EngineManager>>,
    password: String,
    path: String,
) -> Result<(), String> {
    let blob = tauri::async_runtime::spawn_blocking(move || {
        std::fs::read(path).map_err(|_| "key import failed".to_string())
    })
    .await
    .map_err(|_| "key import failed".to_string())??;
    let key = crypto::import(&blob, &password).map_err(|_| "key import failed".to_string())?;
    write_key(&app, &key)?;
    engine.set_names_key(crypto::to_b64(&key));
    engine.restart();
    Ok(())
}
