import { commands } from "@/bindings";

/**
 * Запись с микрофона → распознавание (B-25, вынесено из TutorSettings).
 *
 * MediaRecorder → webm → temp-файл в app dir → `transcribeFileToString`.
 * Ядро без React, чтобы vitest (node-окружение, без jsdom) гонял настоящий
 * путь с замоканными `commands`; `useMicTranscribe` — тонкая обёртка.
 *
 * Каждый провал — состояние `error`, а не тишина: раньше `getAppDirPath`
 * error и transcribe error молча ничего не делали.
 */

export type MicTranscribeErrorKind = "mic" | "appDir" | "write" | "transcribe";

export interface MicTranscribeError {
  kind: MicTranscribeErrorKind;
  detail?: string;
}

export type MicTranscribeStatus = "idle" | "recording" | "transcribing";

export interface MicTranscribeState {
  status: MicTranscribeStatus;
  error: MicTranscribeError | null;
}

export const MIC_IDLE: MicTranscribeState = { status: "idle", error: null };

export type TranscribeOutcome =
  | { ok: true; text: string }
  | { ok: false; error: MicTranscribeError };

const detailOf = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** webm-блоб → temp-файл `fileName` в app dir → распознанный текст. */
export async function transcribeRecording(
  blob: Blob,
  fileName: string,
  language: string | null,
): Promise<TranscribeOutcome> {
  let dir;
  try {
    dir = await commands.getAppDirPath();
  } catch (e) {
    return { ok: false, error: { kind: "appDir", detail: detailOf(e) } };
  }
  if (dir.status !== "ok") {
    return { ok: false, error: { kind: "appDir", detail: dir.error } };
  }

  const tempPath = `${dir.data}/${fileName}`;
  try {
    const bytes = new Uint8Array(await blob.arrayBuffer());
    const { writeFile } = await import("@tauri-apps/plugin-fs");
    await writeFile(tempPath, bytes);
  } catch (e) {
    return { ok: false, error: { kind: "write", detail: detailOf(e) } };
  }

  let res;
  try {
    res = await commands.transcribeFileToString(
      tempPath,
      language,
      null,
      false,
      null,
      "plain",
      null,
    );
  } catch (e) {
    return { ok: false, error: { kind: "transcribe", detail: detailOf(e) } };
  }
  if (res.status !== "ok") {
    return { ok: false, error: { kind: "transcribe", detail: res.error } };
  }
  return { ok: true, text: res.data.trim() };
}

interface RecorderLike {
  ondataavailable: ((e: { data: Blob }) => void) | null;
  onstop: (() => void) | null;
  start(): void;
  stop(): void;
}

export interface MicEnv {
  getUserMedia: () => Promise<MediaStream>;
  createRecorder: (stream: MediaStream) => RecorderLike;
}

const browserEnv: MicEnv = {
  getUserMedia: () => navigator.mediaDevices.getUserMedia({ audio: true }),
  createRecorder: (stream) =>
    new MediaRecorder(stream, { mimeType: "audio/webm" }) as RecorderLike,
};

export interface MicTranscriberOptions {
  /** Отдельное имя temp-файла на каждого потребителя. */
  fileName: string;
  /** Читается в момент остановки — язык можно сменить во время записи. */
  getLanguage: () => string | null;
  onText: (text: string) => void;
  onState: (state: MicTranscribeState) => void;
  env?: MicEnv;
}

export interface MicTranscriber {
  start(): Promise<void>;
  stop(): void;
  /** Размонтирование: глушит поток, распознавание не запускается. */
  dispose(): void;
}

export function createMicTranscriber(
  opts: MicTranscriberOptions,
): MicTranscriber {
  const env = opts.env ?? browserEnv;
  let state: MicTranscribeState = MIC_IDLE;
  let recorder: RecorderLike | null = null;
  let stream: MediaStream | null = null;
  let disposed = false;

  const set = (next: MicTranscribeState) => {
    state = next;
    if (!disposed) opts.onState(next);
  };
  const releaseStream = () => {
    stream?.getTracks().forEach((tr) => tr.stop());
    stream = null;
  };

  const start = async () => {
    if (disposed || state.status !== "idle") return;
    set(MIC_IDLE);
    const chunks: Blob[] = [];
    try {
      stream = await env.getUserMedia();
      const rec = env.createRecorder(stream);
      recorder = rec;
      rec.ondataavailable = (e) => {
        if (e.data.size > 0) chunks.push(e.data);
      };
      rec.onstop = async () => {
        releaseStream();
        if (disposed) return;
        // status уже "transcribing" — его выставил stop()
        const out = await transcribeRecording(
          new Blob(chunks, { type: "audio/webm" }),
          opts.fileName,
          opts.getLanguage(),
        );
        if (disposed) return;
        if (out.ok) {
          set(MIC_IDLE);
          opts.onText(out.text);
        } else {
          console.error(
            `mic transcribe failed (${out.error.kind}):`,
            out.error,
          );
          set({ status: "idle", error: out.error });
        }
      };
      rec.start();
      set({ status: "recording", error: null });
    } catch (e) {
      recorder = null;
      releaseStream();
      set({ status: "idle", error: { kind: "mic", detail: detailOf(e) } });
    }
  };

  // Рекордер отдаётся ровно один раз: повторный stop() у MediaRecorder
  // бросает InvalidStateError.
  const takeRecorder = () => {
    const rec = state.status === "recording" ? recorder : null;
    recorder = null;
    return rec;
  };

  const stop = () => {
    const rec = takeRecorder();
    if (!rec) return;
    set({ status: "transcribing", error: null });
    rec.stop();
  };

  const dispose = () => {
    const rec = takeRecorder();
    disposed = true;
    rec?.stop();
    releaseStream();
  };

  return { start, stop, dispose };
}

/** i18n-ключ под вид ошибки (`micTranscribe.errors.*`). */
export const micErrorKey = (kind: MicTranscribeErrorKind) =>
  `micTranscribe.errors.${kind}`;
