use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

const VAD_FRAME_SAMPLES: usize = 480;
const SILENCE_FRAMES_TO_CLOSE: usize = 5;
const REFRESH: Duration = Duration::from_millis(250);

/// Состояние сессии суфлёра: одна на приложение.
pub struct PrompterSession {
    pub active: AtomicBool,
    pub started: Mutex<Option<Instant>>,
    /// Поколение сеанса: stop→start подряд попадает в сон старого цикла (≤100 мс),
    /// и без счётчика два цикла жили бы вместе и слали двойные события.
    pub generation: AtomicU64,
    /// Язык сценария текущего сеанса — уходит в `TranscribeOpts.language`.
    pub language: Mutex<Option<String>>,
}

impl Default for PrompterSession {
    fn default() -> Self {
        Self {
            active: AtomicBool::new(false),
            started: Mutex::new(None),
            generation: AtomicU64::new(0),
            language: Mutex::new(None),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct PrompterUpdate {
    pub committed: String,
    pub preview: String,
    pub elapsed_ms: u64,
}

#[derive(Clone, Serialize, specta::Type)]
pub struct PrompterStatus {
    pub active: bool,
}

fn elapsed_ms(session: &PrompterSession) -> u64 {
    session
        .started
        .lock()
        .ok()
        .and_then(|started| started.map(|at| at.elapsed().as_millis() as u64))
        .unwrap_or(0)
}

/// Цикл намеренно копирует проверенный путь субтитров из `actions.rs` по §3 спеки:
/// так суфлёр не меняет диктовку и не трогает mute/overlay/history.
pub fn start(
    app: AppHandle,
    session: &PrompterSession,
    language: Option<String>,
) -> Result<(), String> {
    if session.active.load(Ordering::SeqCst) {
        return Ok(());
    }
    let rm = app.state::<std::sync::Arc<crate::managers::audio::AudioRecordingManager>>();
    if rm.is_recording() {
        return Err("микрофон занят другой записью".to_string());
    }
    rm.try_start_recording("prompter")?;
    if let Ok(mut lang) = session.language.lock() {
        *lang = language;
    }
    let generation = session.generation.fetch_add(1, Ordering::SeqCst) + 1;
    session.active.store(true, Ordering::SeqCst);
    if let Ok(mut started) = session.started.lock() {
        *started = Some(Instant::now());
    }
    tauri::async_runtime::spawn(run_loop(app, generation));
    Ok(())
}

pub fn stop(app: &AppHandle, session: &PrompterSession) {
    session.active.store(false, Ordering::SeqCst);
    if let Some(rm) =
        app.try_state::<std::sync::Arc<crate::managers::audio::AudioRecordingManager>>()
    {
        let _ = rm.stop_recording("prompter");
    }
}

async fn run_loop(app: AppHandle, generation: u64) {
    let session = app.state::<PrompterSession>();
    let rm = app.state::<std::sync::Arc<crate::managers::audio::AudioRecordingManager>>();
    let tm = app.state::<std::sync::Arc<crate::managers::transcription::TranscriptionManager>>();
    let vad_model_path = app
        .path()
        .resolve(
            "resources/models/silero_vad_v4.onnx",
            tauri::path::BaseDirectory::Resource,
        )
        .ok();
    let mut vad = vad_model_path
        .as_ref()
        .and_then(|path| path.to_str())
        .and_then(|path| crate::audio_toolkit::SileroVad::new(path, 0.3).ok())
        .map(|silero| crate::audio_toolkit::vad::SmoothedVad::new(Box::new(silero), 15, 15, 2));
    if vad.is_none() {
        log::warn!("prompter: VAD unavailable; using whole-buffer transcription without a window");
    }
    let mut window = vad.as_ref().map(|_| {
        crate::subtitle_window::SubtitleWindow::new(VAD_FRAME_SAMPLES, SILENCE_FRAMES_TO_CLOSE)
    });
    let language = session.language.lock().ok().and_then(|l| l.clone());
    let mut fed_samples = 0usize;
    let mut last_peek = Instant::now();

    let alive = || {
        session.active.load(Ordering::SeqCst)
            && session.generation.load(Ordering::SeqCst) == generation
    };
    while alive() && rm.is_recording() {
        if last_peek.elapsed() >= REFRESH {
            if let Some(samples) = rm.peek_recording() {
                if !samples.is_empty() {
                    let (start, end, closes) =
                        if let (Some(vad), Some(window)) = (vad.as_mut(), window.as_mut()) {
                            use crate::audio_toolkit::VoiceActivityDetector;
                            let mut decisions = Vec::new();
                            while fed_samples + VAD_FRAME_SAMPLES <= samples.len() {
                                let frame = &samples[fed_samples..fed_samples + VAD_FRAME_SAMPLES];
                                decisions.push(vad.is_voice(frame).unwrap_or(false));
                                fed_samples += VAD_FRAME_SAMPLES;
                            }
                            window.observe(&decisions);
                            let plan = window.plan(samples.len());
                            (plan.start, plan.end, plan.closes_utterance)
                        } else {
                            (0, samples.len(), false)
                        };
                    if end > start {
                        let opts = crate::managers::transcription::TranscribeOpts {
                            language: language.clone(),
                            ..Default::default()
                        };
                        if let Ok(text) = tm
                            .transcribe_detailed_with(samples[start..end].to_vec(), opts)
                            .map(|d| d.text)
                        {
                            let (committed, preview) = if let Some(window) = window.as_mut() {
                                if closes {
                                    window.commit(&text);
                                    (window.committed_text().to_string(), String::new())
                                } else {
                                    (window.committed_text().to_string(), text)
                                }
                            } else {
                                (String::new(), text)
                            };
                            let _ = app.emit(
                                "prompter-update",
                                PrompterUpdate {
                                    committed,
                                    preview,
                                    elapsed_ms: elapsed_ms(&session),
                                },
                            );
                        }
                    }
                }
            }
            last_peek = Instant::now();
        }
        tokio::time::sleep(REFRESH.min(Duration::from_millis(100))).await;
    }
    // Нас сменил новый сеанс — его состояние не трогаем и финальное событие не шлём.
    if session.generation.load(Ordering::SeqCst) != generation {
        log::debug!("prompter: superseded loop stopped");
        return;
    }
    session.active.store(false, Ordering::SeqCst);
    let committed = window
        .map(|window| window.committed_text().to_string())
        .unwrap_or_default();
    let _ = app.emit(
        "prompter-update",
        PrompterUpdate {
            committed,
            preview: String::new(),
            elapsed_ms: elapsed_ms(&session),
        },
    );
    if let Ok(mut started) = session.started.lock() {
        *started = None;
    }
    // Не хвостовое выражение: временный MutexGuard жил бы дольше `session` (E0597).
    log::debug!("prompter: loop stopped");
}
