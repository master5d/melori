# melori

melori is a desktop app for one-to-one consultation work: coaching, counselling and similar sessions held over video calls. It records both sides of a call as text on your own computer, keeps notes and sessions per client, and checks the client's consent before it stores or analyses anything.

It is built with Tauri (Rust), React and a small local Python service in `engine/`. It is a fork of Echo, which comes from [Handy](https://github.com/cjpais/Handy). Many internal names, including the crate and the binary, are still `echo`.

Status: source code only. There are no ready-made installers. Development and testing happen on Windows; macOS and Linux code is present but is not tested regularly. Do not install the Linux packages that the build makes: the program is called `echo` and would take the place of the system command `echo`. See [BUILD.md](BUILD.md).

## What it does

- Keeps a card for each client with written consent per kind of data: transcript, video, analysis by a language model, and keeping material after the session.
- Transcribes your microphone and the call's sound during a meeting. Audio and video are not stored for client meetings; text, notes and numbers are.
- Drafts session notes from a template (SOAP, DAP, GROW or your own), a follow-up email and answers to questions about the client's records. Every draft and edit is kept as a separate version.
- Reads a session through several psychology "lenses" (prompts for a language model). The result is model text for the practitioner to check, not a diagnosis.
- Imports old sessions from `.docx`, `.md` and audio or video files.
- Finds words in past sessions and, with an embedding model set, meaning.

The code of the inherited Echo modules is also here: dictation, voice and speech courses, a language tutor, karaoke, a prompter. The melori window does not show them. The course texts are in Russian.

## What works without a server

Nothing in this repository needs the author's machines or an account.

| Function | Needs |
|---|---|
| Clients, consent, sessions, import, word search | Only the app and the local engine |
| Live transcription | A speech model, downloaded once from its public source in Settings → Models |
| Note drafts, questions, email drafts, council | An OpenAI-compatible language model server that you set in Settings |
| Search by meaning | An embedding model on that server |
| Cloned voice playback (inherited, hidden) | Your own voice server or a paid cloud account; off by default |
| Five models without a public download | Your own mirror, set in Settings → Models |

The default address for the language model is a local server, `http://127.0.0.1:11434/v1`, and no model is chosen for you. If you set a remote address, the app warns before session content leaves the computer.

## Requirements

- Node.js 20 or later and [Bun](https://bun.sh/) (the lockfile is `bun.lock`)
- Rust, stable
- Python 3.11 or later, for the engine
- [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system
- On Windows, the Vulkan SDK, LLVM and Ninja, with LLVM on `PATH`; see [BUILD.md](BUILD.md)
- `ffmpeg` on `PATH`, to import recordings

## Install and run

```bash
git clone https://github.com/master5d/melori.git
cd melori
bun install --frozen-lockfile
bash scripts/setup-engine.sh      # Windows: ./scripts/setup-engine.ps1
bun run tauri dev
```

`bun run tauri build` makes a release build. The first Rust build compiles the speech libraries and takes a long time.

## Test

```bash
bun run test:unit
bun x tsc --noEmit
bun run lint

# engine; on Windows the interpreter is engine/.venv/Scripts/python.exe
engine/.venv/bin/python -m pip install -e "engine[dev]"
engine/.venv/bin/python -m pytest engine

# Rust crates that do not need the speech libraries
cd src-tauri
cargo test -p echo-config -p echo-text -p echo-audio -p echo-voice -p echo-history-mcp -p melori-consult
```

Tests of the `echo` application crate do not start on Windows; use `cargo check -p echo` there.

## Settings from the environment

You set most options in the app. These variables are optional. The app passes the engine its port, token and keys itself.

| Variable | Example | Meaning |
|---|---|---|
| `MELORI_DATA_DIR` | `/srv/melori-data` | Folder for client data; overrides the choice made in Settings |
| `MELORI_COUNCIL_CONCURRENCY` | `4` | How many council lenses run at once, at most 6 |

When you run the engine alone (`python -m melori_engine`), it also reads `MELORI_ENGINE_TOKEN` (required, 16 characters or more), `MELORI_ENGINE_PORT` (`8765`), `MELORI_LLM_BASE_URL` (`http://127.0.0.1:11434/v1`), `MELORI_LLM_MODEL`, `MELORI_LLM_API_KEY`, `MELORI_LLM_TIMEOUT`, `MELORI_EMBED_MODEL` and `MELORI_CORPUS_DIR`.

## Client data

- The default folder is `%APPDATA%\melori` on Windows, `~/Library/Application Support/melori` on macOS and `~/.local/share/melori` on Linux. You can choose another folder on first launch or later. The app checks whether the disk is encrypted and whether the folder is synced to a cloud.
- Without the "keep" permission, nothing about a session stays on disk after it ends.
- If consent is withdrawn, a running meeting stops. Deleting a client deletes the client's folder.
- The engine listens on the loopback address only and needs a token that changes with every run.
- Before a request goes to a remote model, names from the client's encrypted name list are replaced with labels.

## Limits

- Name replacement covers capitalised forms of names on the list. Other names and identifying details can remain in the text.
- Imported recordings have no separation of speakers: every line is marked as the client's.
- melori helps with some safeguards that privacy rules such as HIPAA ask for. It does not make a practice compliant. You are responsible for consent and for the laws where you work.
- The app does not check for updates: no update address is configured.
- Local neural voices and the per-sound pronunciation check use the bundled eSpeak NG program, which is included for Windows only.
- The inherited "external script" paste method runs the program at the path saved in settings without checking it. It is off unless you choose it.
- Speaker labels for file transcription are not in the default build; build with `--features diarization`.

## Licence

MIT, see [LICENSE](LICENSE). Parts of the code come from Handy and other projects; see [NOTICE](NOTICE) and [THIRD_PARTY.md](THIRD_PARTY.md). The bundled eSpeak NG program is a separate work under GPL-3.0-or-later. Its licence is in `src-tauri/resources/tts/espeak-ng/COPYING`. The method, the persona text and the questionnaire of the language tutor (LINGVÆTICA) were contributed by an independent author and are published under MIT with his permission; his name is available from the maintainer on request. Speech models are downloaded separately and have their own licences.
