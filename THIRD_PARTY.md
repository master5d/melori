# Third-party software

melori itself is under the MIT License (see [LICENSE](LICENSE)). This file lists code, data and
programs from other projects that are in this repository, and points to the licences of what the
build downloads.

## Handy

Echo, and through it melori, is derived from [Handy](https://github.com/cjpais/Handy) (MIT, Copyright (c) 2025 CJ Pais). The full notice is in [NOTICE](NOTICE).

## Supertonic

`src-tauri/crates/echo-voice-supertonic` is a port of the Rust example from [supertone-inc/supertonic](https://github.com/supertone-inc/supertonic). The model weights are not in this repository; the user downloads them, under the BigScience OpenRAIL-M licence.

```
MIT License

Copyright (c) 2025 Supertone Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## PitchDetect

`src/components/settings/karaoke/pitchDetect.ts` is adapted from the `autoCorrelate` function of [cwilso/PitchDetect](https://github.com/cwilso/PitchDetect).

```
The MIT License (MIT)

Copyright (c) 2014 Chris Wilson

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Silero VAD

`src-tauri/resources/models/silero_vad_v4.onnx` is the version 4 model from [snakers4/silero-vad](https://github.com/snakers4/silero-vad).

```
MIT License

Copyright (c) 2020-present Silero Team

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## GigaAM

`src-tauri/resources/models/gigaam_vocab.txt` is the vocabulary of the GigaAM v3 speech model from [salute-developers/GigaAM](https://github.com/salute-developers/GigaAM).

```
MIT License

Copyright (c) 2026 Giga

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Tauri

`src-tauri/nsis/installer.nsi` is based on the installer template of [tauri-apps/tauri](https://github.com/tauri-apps/tauri) (MIT or Apache-2.0, used here under MIT).

```
MIT License

Copyright (c) 2017 - Present Tauri Apps Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Language tutor (LINGVÆTICA)

The method, the persona text and the questionnaire of the language tutor (`src/lingua/`,
`src-tauri/src/commands/lingua.rs`) were contributed by an independent author. They are not the
maintainer's own work. They are published under the MIT License with the author's permission. His
name is available from the maintainer on request.

## Start and stop sounds

The four WAV files in `src-tauri/resources/` are not third-party work. `scripts/make-sounds.py`
makes them from formulas, without recordings or samples.

## eSpeak NG (GPL-3.0-or-later)

`src-tauri/resources/tts/espeak-ng/` holds the eSpeak NG 1.52.0 program for Windows and its data.
melori starts it as a separate process and does not link to it. The GPL applies to the files in
that folder, not to melori. The folder contains the full licence text (`COPYING`), the notices for
parts of eSpeak NG under other licences (`COPYING.BSD2`, `COPYING.UCD`) and
`THIRD-PARTY-LICENSES.txt`, which says where the corresponding source code is:
<https://github.com/espeak-ng/espeak-ng/releases/tag/1.52.0>.

## Packages downloaded by the build

- JavaScript packages are listed in `package.json` and `bun.lock`, Rust crates in the `Cargo.toml`
  files and `src-tauri/Cargo.lock`, Python packages in `engine/pyproject.toml`. Each has its own
  licence. `src-tauri/deny.toml` lists the licences accepted for Rust crates; check them with
  `cargo deny check licenses`.
- Six Rust dependencies come from Git instead of crates.io: the forks `transcribe-rs`, `speakrs`,
  `rodio` and `vad-rs` from <https://github.com/master5d>, `rdev` from
  <https://github.com/rustdesk-org/rdev> and `tauri-nspanel` (macOS only) from
  <https://github.com/ahkohd/tauri-nspanel>. The forks keep their upstream licences.
- The fonts Literata, IBM Plex Sans and IBM Plex Mono come from the `@fontsource` packages, under
  the SIL Open Font License 1.1.

## Speech models

Speech and voice models are not in this repository, except for the two Silero and GigaAM files
above. `src-tauri/resources/models.json` records the source, licence and checksum of each model that
the app can download. Some have conditions of their own: the Parakeet and Canary models are under
CC BY 4.0 (attribution), and Supertonic 3 is under OpenRAIL-M (limits on use).
