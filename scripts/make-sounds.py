#!/usr/bin/env python3
"""Make the start and stop sounds of the app from formulas; no recordings or samples are used.

    python scripts/make-sounds.py [folder]     default: src-tauri/resources

Four mono 16-bit WAV files at 44.1 kHz. "marimba" is two struck notes, rising for start and
falling for stop. "pop" is two short tones that glide in pitch, up for start and down for stop."""
from __future__ import annotations

import io
import math
import struct
import sys
import wave
from pathlib import Path

RATE = 44100
PEAK = 0.8  # of full scale
FADE_IN, FADE_OUT = 0.004, 0.06  # seconds; both ends reach zero, so there is no click


def bar(t: float, freq: float) -> float:
    """A struck wooden bar: the base tone and a short overtone near four times its pitch."""
    return (math.sin(2 * math.pi * freq * t) * math.exp(-t * 9)
            + 0.25 * math.sin(2 * math.pi * 3.93 * freq * t) * math.exp(-t * 32))


def blip(t: float, start: float, end: float) -> float:
    """A round tone that glides from one pitch to another in about 0.1 s."""
    phase = end * t + (start - end) * 0.03 * (1 - math.exp(-t / 0.03))
    return math.sin(2 * math.pi * phase) * math.exp(-t * 12)


# name: (length in seconds, [(start of the note, note)])
SOUNDS = {
    "marimba_start": (0.40, [(0.0, lambda t: bar(t, 523.25)), (0.11, lambda t: bar(t, 783.99))]),
    "marimba_stop": (0.75, [(0.0, lambda t: bar(t, 783.99)), (0.16, lambda t: bar(t, 523.25))]),
    "pop_start": (0.40, [(0.0, lambda t: blip(t, 260, 520)), (0.12, lambda t: blip(t, 390, 780))]),
    "pop_stop": (0.75, [(0.0, lambda t: blip(t, 780, 390)), (0.18, lambda t: blip(t, 520, 260))]),
}


def ramp(x: float) -> float:
    return 0.5 - 0.5 * math.cos(math.pi * min(max(x, 0.0), 1.0))


def samples(name: str) -> list[int]:
    length, notes = SOUNDS[name]
    count = round(length * RATE)
    raw = []
    for i in range(count):
        t = i / RATE
        value = sum(note(t - at) * ramp((t - at) / FADE_IN) for at, note in notes if t >= at)
        raw.append(value * ramp((count - 1 - i) / RATE / FADE_OUT))
    scale = PEAK * 32767 / max(map(abs, raw))
    return [round(v * scale) for v in raw]


def wav(name: str) -> bytes:
    data = samples(name)
    out = io.BytesIO()
    with wave.open(out, "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(RATE)
        f.writeframes(struct.pack(f"<{len(data)}h", *data))
    return out.getvalue()


def main() -> int:
    default = Path(__file__).resolve().parents[1] / "src-tauri" / "resources"
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else default
    for name in SOUNDS:
        (folder / f"{name}.wav").write_bytes(wav(name))
        print(folder / f"{name}.wav")
    return 0


if __name__ == "__main__":
    sys.exit(main())
