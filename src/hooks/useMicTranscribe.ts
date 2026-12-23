import { useEffect, useRef, useState } from "react";
import {
  createMicTranscriber,
  MIC_IDLE,
  type MicTranscribeError,
  type MicTranscriber,
  type MicTranscribeState,
} from "./micTranscribe";

export interface UseMicTranscribeOptions {
  /** Имя temp-файла в app dir — у каждого потребителя своё. */
  fileName: string;
  /** Язык распознавания; `null` — автоопределение. */
  language: string | null;
  onText: (text: string) => void;
}

export interface UseMicTranscribe {
  isRecording: boolean;
  isTranscribing: boolean;
  error: MicTranscribeError | null;
  start: () => Promise<void>;
  stop: () => void;
  toggle: () => void;
}

/** Микрофон → текст. Логика — в `createMicTranscriber` (micTranscribe.ts). */
export function useMicTranscribe(
  opts: UseMicTranscribeOptions,
): UseMicTranscribe {
  const [state, setState] = useState<MicTranscribeState>(MIC_IDLE);
  const latest = useRef(opts);
  latest.current = opts;

  const ctrlRef = useRef<MicTranscriber | null>(null);
  const ctrl = () => {
    if (!ctrlRef.current) {
      ctrlRef.current = createMicTranscriber({
        fileName: latest.current.fileName,
        getLanguage: () => latest.current.language,
        onText: (text) => latest.current.onText(text),
        onState: setState,
      });
    }
    return ctrlRef.current;
  };

  useEffect(
    () => () => {
      ctrlRef.current?.dispose();
      ctrlRef.current = null;
    },
    [],
  );

  const start = () => ctrl().start();
  const stop = () => ctrl().stop();
  const isRecording = state.status === "recording";
  const toggle = () => {
    if (isRecording) stop();
    else void start();
  };

  return {
    isRecording,
    isTranscribing: state.status === "transcribing",
    error: state.error,
    start,
    stop,
    toggle,
  };
}
