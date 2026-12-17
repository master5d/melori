import { describe, it, expect, vi, beforeEach } from "vitest";

const { getAppDirPath, transcribeFileToString, writeFile } = vi.hoisted(() => ({
  getAppDirPath: vi.fn(),
  transcribeFileToString: vi.fn(),
  writeFile: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: { getAppDirPath, transcribeFileToString },
}));
vi.mock("@tauri-apps/plugin-fs", () => ({ writeFile }));

import {
  createMicTranscriber,
  micErrorKey,
  type MicEnv,
  type MicTranscribeState,
} from "./micTranscribe";
import en from "@/i18n/locales/en/translation.json";

// vitest здесь — чистый Node (без jsdom/@testing-library, см.
// vitest.config.ts), поэтому гоняется ядро `useMicTranscribe` —
// createMicTranscriber — с поддельными getUserMedia/MediaRecorder.
function fakeEnv() {
  const trackStop = vi.fn();
  const stream = { getTracks: () => [{ stop: trackStop }] } as never;
  const recorder = {
    ondataavailable: null as ((e: { data: Blob }) => void) | null,
    onstop: null as (() => Promise<void> | void) | null,
    start: vi.fn(),
    stop: vi.fn(function (this: void) {
      recorder.ondataavailable?.({ data: new Blob(["webm-bytes"]) });
      return recorder.onstop?.();
    }),
  };
  const env: MicEnv = {
    getUserMedia: vi.fn(async () => stream),
    createRecorder: vi.fn(() => recorder),
  };
  return { env, recorder, trackStop };
}

/** Запись → стоп → дождаться распознавания; вернуть все состояния и текст. */
async function runOnce(env: MicEnv, recorder: { stop: () => unknown }) {
  const states: MicTranscribeState[] = [];
  const onText = vi.fn();
  const mic = createMicTranscriber({
    fileName: "temp_test.webm",
    getLanguage: () => null,
    onText,
    onState: (s) => states.push(s),
    env,
  });
  await mic.start();
  mic.stop();
  await (recorder.stop as ReturnType<typeof vi.fn>).mock.results[0]?.value;
  return { states, onText, last: states[states.length - 1] };
}

describe("useMicTranscribe core (createMicTranscriber)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.spyOn(console, "error").mockImplementation(() => {});
    getAppDirPath.mockResolvedValue({ status: "ok", data: "/app" });
    writeFile.mockResolvedValue(undefined);
    transcribeFileToString.mockResolvedValue({
      status: "ok",
      data: "  salve magister \n",
    });
  });

  it("success: recording → transcribing → idle, trimmed text delivered", async () => {
    const { env, recorder, trackStop } = fakeEnv();
    const { states, onText, last } = await runOnce(env, recorder);

    expect(states.map((s) => s.status)).toEqual([
      "idle",
      "recording",
      "transcribing",
      "idle",
    ]);
    expect(last.error).toBeNull();
    expect(onText).toHaveBeenCalledWith("salve magister");
    expect(writeFile).toHaveBeenCalledWith(
      "/app/temp_test.webm",
      expect.any(Uint8Array),
    );
    // язык прокидывается как есть (null = авто), формат plain
    expect(transcribeFileToString).toHaveBeenCalledWith(
      "/app/temp_test.webm",
      null,
      null,
      false,
      null,
      "plain",
      null,
    );
    expect(trackStop).toHaveBeenCalled();
  });

  // На старом TutorSettings `if (dir.status !== "ok") return;` — тишина.
  it("getAppDirPath error → error state (not silence), no transcribe call", async () => {
    getAppDirPath.mockResolvedValue({ status: "error", error: "no app dir" });
    const { env, recorder } = fakeEnv();
    const { onText, last } = await runOnce(env, recorder);

    expect(last).toEqual({
      status: "idle",
      error: { kind: "appDir", detail: "no app dir" },
    });
    expect(onText).not.toHaveBeenCalled();
    expect(transcribeFileToString).not.toHaveBeenCalled();
  });

  // На старом TutorSettings ветка `res.status !== "ok"` не делала ничего.
  it("transcribe error → error state with backend detail", async () => {
    transcribeFileToString.mockResolvedValue({
      status: "error",
      error: "no model selected",
    });
    const { env, recorder } = fakeEnv();
    const { onText, last } = await runOnce(env, recorder);

    expect(last).toEqual({
      status: "idle",
      error: { kind: "transcribe", detail: "no model selected" },
    });
    expect(onText).not.toHaveBeenCalled();
  });

  it("writeFile throwing → write error state", async () => {
    writeFile.mockRejectedValue(new Error("EACCES"));
    const { env, recorder } = fakeEnv();
    const { last } = await runOnce(env, recorder);

    expect(last).toEqual({
      status: "idle",
      error: { kind: "write", detail: "EACCES" },
    });
  });

  it("getUserMedia rejected → mic error, never recording", async () => {
    const { env } = fakeEnv();
    env.getUserMedia = vi.fn(async () => {
      throw new Error("NotAllowedError");
    });
    const states: MicTranscribeState[] = [];
    const mic = createMicTranscriber({
      fileName: "x.webm",
      getLanguage: () => null,
      onText: vi.fn(),
      onState: (s) => states.push(s),
      env,
    });
    await mic.start();

    expect(states.some((s) => s.status === "recording")).toBe(false);
    expect(states[states.length - 1].error?.kind).toBe("mic");
  });

  it("a new start clears the previous error", async () => {
    getAppDirPath.mockResolvedValueOnce({ status: "error", error: "x" });
    const { env, recorder } = fakeEnv();
    const states: MicTranscribeState[] = [];
    const mic = createMicTranscriber({
      fileName: "x.webm",
      getLanguage: () => "ru",
      onText: vi.fn(),
      onState: (s) => states.push(s),
      env,
    });
    await mic.start();
    mic.stop();
    await recorder.stop.mock.results[0].value;
    expect(states[states.length - 1].error).not.toBeNull();

    await mic.start();
    expect(states[states.length - 1]).toEqual({
      status: "recording",
      error: null,
    });
  });

  it("stop is idempotent (MediaRecorder.stop twice throws in browsers)", async () => {
    const { env, recorder } = fakeEnv();
    const mic = createMicTranscriber({
      fileName: "x.webm",
      getLanguage: () => null,
      onText: vi.fn(),
      onState: () => {},
      env,
    });
    await mic.start();
    mic.stop();
    mic.stop();
    await recorder.stop.mock.results[0].value;
    expect(recorder.stop).toHaveBeenCalledTimes(1);
  });

  it("dispose while recording releases the mic and skips transcription", async () => {
    const { env, recorder, trackStop } = fakeEnv();
    const onState = vi.fn();
    const mic = createMicTranscriber({
      fileName: "x.webm",
      getLanguage: () => null,
      onText: vi.fn(),
      onState,
      env,
    });
    await mic.start();
    onState.mockClear();
    mic.dispose();
    await recorder.stop.mock.results[0].value;

    expect(trackStop).toHaveBeenCalled();
    expect(getAppDirPath).not.toHaveBeenCalled();
    expect(onState).not.toHaveBeenCalled();
  });

  it("every error kind has an en string under micTranscribe.errors.*", () => {
    const kinds = ["mic", "appDir", "write", "transcribe"] as const;
    const errors = en.micTranscribe.errors as Record<string, string>;
    for (const kind of kinds) {
      expect(micErrorKey(kind)).toBe(`micTranscribe.errors.${kind}`);
      expect(errors[kind]).toBeTruthy();
    }
  });
});
