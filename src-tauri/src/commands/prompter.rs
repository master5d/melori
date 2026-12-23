use tauri::{AppHandle, State};

use crate::prompter::{PrompterSession, PrompterStatus};

#[tauri::command]
#[specta::specta]
pub async fn prompter_start(
    app: AppHandle,
    session: State<'_, PrompterSession>,
    language: Option<String>,
) -> Result<(), String> {
    crate::prompter::start(app, &session, language)
}

#[tauri::command]
#[specta::specta]
pub async fn prompter_stop(
    app: AppHandle,
    session: State<'_, PrompterSession>,
) -> Result<(), String> {
    crate::prompter::stop(&app, &session);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn prompter_status(session: State<'_, PrompterSession>) -> PrompterStatus {
    PrompterStatus {
        active: session.active.load(std::sync::atomic::Ordering::SeqCst),
    }
}
