# Echo architecture

This document describes the Echo application architecture.
Transferred verbatim from `AGENTS.md` on 2026-10-04.
Tree revision: 2026-10-04; this section rots faster than code—when `src-tauri/src/` changes, update it here.

## Architecture Overview

**Echo** is a cross-platform desktop speech-to-text application built with Tauri 2.x. It is designed for ultra-low latency bilingual (RU/EN) transcription.

### Backend Structure (src-tauri/src/)

- `lib.rs` - Main entry point, Tauri setup, manager initialization.
- `managers/` - Core business logic:
  - `audio_recording.rs` - Audio stream management with `cpal`.
  - `transcription.rs` - Orchestrates ML inference (Whisper/Parakeet).
- `heuristics.rs` - Linguistic intelligence:
  - `to_camel_case()` - Developer-centric text transformation.
  - `auto_punctuate()` - Bilingual punctuation rules (comma before "но", "которой", etc.).
- `actions.rs` - Global shortcut handlers, the `process_transcription_output`
  pipeline, and context-aware formatting logic.
- `voice_commands.rs` - Wispr-inspired transforms: Command Mode detection
  (`detect_prefix_command`, `strip_submit_command`), snippet expansion,
  self-correction, spoken-list formatting, the built-in developer dictionary, and
  voice-capture intent detection (`parse_capture_phrases`, `detect_capture`).
- `capture.rs` - Voice capture: when a dictation starts with a configured trigger
  phrase, the remainder is written as a timestamped markdown note to `capture_folder`
  (via `process_transcription_output`) instead of being pasted into the active app.
- `platform/` - OS/UX peripherals grouped by module: `overlay.rs` (stealth UX,
  `WS_EX_NOACTIVATE`), `clipboard.rs` (paste + auto-submit), `input.rs`,
  `tray.rs`, `signal_handle.rs`, `audio_feedback.rs`.
- `meeting/` - The **Meeting Copilot** (cluely-style local meeting assistant):
  `capture.rs` (dual mic + WASAPI-loopback capture), `session.rs` (in-memory
  source-tagged `LiveTranscript`), `transcribe.rs` (VAD-gated per-source ASR loop),
  `window.rs` (floating panel), `analyze.rs` (Business→Brief / Session→SOAP analysis
  via the post-process LLM), `persist.rs` (markdown session save + auto-tags),
  `council.rs` (SSE client for the wellbeing psych-council bridge). Commands live in
  `commands/meeting.rs`; the React panel is `src/meeting/MeetingCopilot.tsx`. The
  capture path is local-only; the only network egress is the user-opted analysis LLM
  call and the loopback `consult_council` to the wellbeing sidecar.

### Workspace crates (`src-tauri/crates/`)

The backend is a Cargo workspace: the app crate (`src-tauri/`) plus **Tauri-free
leaf/core crates** that are unit-tested natively (no ML linkage): `echo-config`
(shared config types incl. `AppSettings` + the `PhonemeReport` bindings types),
`echo-text` (heuristics/voice-commands/transcript-format + `phoneme` — IPA
segmentation + Needleman-Wunsch alignment for the Course pronunciation trainer),
`echo-audio` (`audio_toolkit`), `echo-core` (the ML inference
spine — model catalog + transcription — injected via `EventSink`/`SettingsAccess`
traits, wired in `src/core_bridge.rs`), and **`echo-voice`** (the cloned-voice
layer: profile store, markdown→speech chunker, `SidecarRemote` HTTP engine,
`VoiceRouter` + SAPI fallback, idempotent narration). The app bridges echo-voice
via `src/voice_bridge.rs` + `src/tts/cloned.rs`. The local TTS crates
`echo-voice-local` and `echo-voice-supertonic` are described below. **`echo-history-mcp`**
is a standalone binary, not linked into the app: a read-only MCP server (stdio,
newline-delimited JSON-RPC 2.0, no MCP SDK) over the SQLite history the app writes
(`<app_data_dir>/history.db`) — no writes, no network, no logging of dictation content.

### Voice cloning (sidecar)

Echo can read replies aloud and narrate long-form text in a **cloned voice**
(`--voice-add/list/remove`, `--narrate`, or `tts_voice_mode = cloned`). Synthesis
has three tiers: `echo-voice::SidecarRemote` calls **Qwen3-TTS** (mlx-audio,
Apache-2.0) on a self-hosted voice server reached over the network (`/voice/…`) for **cloned**
voice; a **local in-process neural floor** (`echo-voice-local`) reads replies aloud
fully offline; and the system (SAPI) voice is the terminal floor. `VoiceRouter`
routes across them by `voice_tier` (`Auto`/`LocalOnly`/`SidecarOnly`). Profiles live
under `voices/` in the app data directory.

**Local in-process floor (`echo-voice-local`):** a Tauri-free crate implementing the
`VoiceEngine` trait — both RU and EN via **Piper VITS** ONNX models (run through the
shared `ort` `=2.0.0-rc.12` runtime, single onnxruntime), phonemized by a bundled
**espeak-ng** helper invoked as a subprocess (`-q --ipa --path <data> -v <ru|en-us>`).
espeak-ng is GPL-3.0, shipped as a separate binary under `resources/tts/espeak-ng/`
(process-boundary aggregation → Echo stays under its own MIT license; see its `THIRD-PARTY-LICENSES.txt`).
Piper models (`piper-ru-irina`, `piper-en-amy`, MIT) register in the model manifest as
`EngineType::PiperTts` and are **filtered out of the ASR model picker** (`is_asr()` guards
`get_available_models`/auto-select/stale-selection). `voice_bridge` resolves the espeak
resource + the model dirs and fills the router's `local` slot; missing assets → `None`
→ SAPI floor. This tier is **whole-WAV only** (no PCM streaming — that stays sidecar-only).
Voice **cloning** locally is deferred (the seam reuses this engine).

**Local TTS engine selection (`echo-voice-supertonic`):** the local-tier defaults to
**Supertonic** (higher quality) and falls back to **Piper** via the `local_tts_engine`
setting (`"supertonic"` or `"piper"`, default `"supertonic"`). The engine chain is:
selected engine → fallback engine → SAPI floor. Engine selection and voice changes
(`change_local_tts_engine_setting` / `change_supertonic_voice_setting` commands) trigger
a rebuild via `voice_bridge::install_local_readback`. The `echo-voice-supertonic` crate
is a Tauri-free leaf (unit-tested on Windows only; model weights via OpenRAIL-M license
are user-downloaded at runtime, not redistributed). Voice profiles stay engine-agnostic;
voice names (Supertonic: M1–M5, F1–F5) are routed per engine; Piper falls through to
SAPI if unavailable.

**Pronunciation trainer (Course/Tutor) reuses the same espeak-ng.** The
`phoneme_compare(reference, spoken, lang)` command phonemizes both sides
per-word via the bundled espeak (`Phonemizer::text_to_words_ipa`), aligns them
with the pure `echo-text::phoneme` logic, and returns a `PhonemeReport`. It is
**Windows-only** (espeak bundled there) — off-Windows / unresolved resource →
`Err("unavailable")`, and the Tutor UI falls back to the word-level `tutor_score`
(which is untouched, since Karaoke depends on it). Phoneme feedback is
text-derived (phonemizes the STT transcript), not acoustic.

**Readback routing (`tts/mod.rs::run_playback`):** interactive reply-readback reaches
the local tier whenever the sidecar isn't in play. A separate `LocalReadbackEngine`
(`tts/local_readback.rs`, distinct from `ClonedVoiceEngine` so `list_voices` stays
SAPI-facing) holds a `LocalOnly` router + a synthetic language-only profile and is
installed on `TtsManager` (`set_local_engine`) whenever local models are present —
independent of `tts_voice_mode`, so default **System** mode gets Piper too. The
low-latency sidecar streaming path runs only when `cloned.stream_eligible()`
(`VoiceRouter::allows_sidecar()` && `health()`); otherwise the whole-utterance branch
synthesizes **local Piper first, SAPI floor second**, played through the unchanged
`PlaybackGate`-guarded `Sink` (barge-in intact). Net: System/offline/`LocalOnly`
→ Piper; `SidecarOnly` with sidecar down → SAPI; cloned + sidecar healthy → unchanged
streaming; SAPI is always the terminal floor.

**Streaming readback (Epic C):** reply readback is low-latency. **Lever 1**
pipelines the reply into sentence chunks (`echo_voice::stream`), synthesizing each
via the batch `/v1/audio/speech` and appending to one gapless rodio `Sink`.
**Lever 2** streams raw s16le PCM (24 kHz mono, 10-byte `EPCM` preamble) from
`/v1/audio/speech/stream` (mlx `generate(stream=True)`, served by an **`async def`**
endpoint — MLX GPU streams are thread-local), decoded in `echo_voice::pcm` and
played via a `PcmStreamSource` jitter buffer. `TtsManager.speak` runs a
**PCM-stream → Lever-1 batch cloned → SAPI** fallback ladder with cancel barge-in.
Deploy + HTTP contract: `docs/echo-voice-sidecar.md`; usage + consent + acceptance
checklist: `docs/voice-cloning.md`.

### Key Architecture Patterns

**Wait-and-Notify Concurrency:** The `TranscriptionCoordinator` manages the singleton inference engine, allowing real-time subtitles and final dictation tasks to share resources without race conditions.

**Context-Aware Formatting:** The backend probes the active window and adjusts output. The
policy is no longer hardcoded: `echo_config::resolve_app_policy(title, &settings.app_profiles)`
returns an `AppPolicy` (strip trailing punctuation / camelCase trigger / per-app
post-processing prompt). **First matching user profile wins over the built-in code-editor
list; an empty `app_profiles` reproduces the previous behaviour byte-for-byte** (pinned by
test). A profile naming a prompt id that no longer exists falls back to the globally selected
prompt — `effective_prompt_id()` is the single source of truth for both synthesis and history,
because a typo in a profile must not silently disable the LLM step.

**Write Mode (`write_mode.rs`):** select text in any app → speak an instruction → the
selection is replaced. Selection is captured via a clipboard round-trip (Ctrl+C through the
existing enigo layer); **the user's clipboard is restored on every exit path, including the
error path**. Non-text clipboards (image/files) are not preserved — same as the existing
paste path, documented in the module. The LLM call reuses `run_llm_prompt` — provider/model
policy unchanged. The coordinator is untouched; the hotkey binding is a separate slice.

**Onboarding wizard (`src/onboarding/`):** overlay above the shell (same `inert` pattern as
Settings), 4 steps, completion flag in `localStorage`. **There is deliberately no "model"
step** — the legacy first-run flow in `App.tsx` (`accessibility → model`) already asks for it,
and a second ask would be a duplicate.

**Stealth UX:** The floating recording pill (`src/overlay/`, Warm Studio — see Frontend & design) never steals window focus (`WS_EX_NOACTIVATE`), giving peripheral feedback. Note: because the overlay never takes focus, the pill's Esc-cancel is best-effort/likely-inert in prod — the click ✕ is the working cancel path; a true global Esc would need a Rust global shortcut.

### Technology Stack

- `whisper-rs` - GPU-accelerated Whisper inference.
- `transcribe-rs` - Parakeet V3 engine.
- `ort-directml` - ONNX acceleration for Windows.
- `windows-rs` - Deep Win32 integration.


