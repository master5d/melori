import { create } from "zustand";
import { persist } from "zustand/middleware";

export type PrompterMode = "voice" | "auto" | "manual";

export interface PrompterState {
  fontPx: number;
  colChars: number;
  maxWords: number;
  anchors: boolean;
  leadSec: number;
  gapSec: number;
  tempo: number;
  mirror: boolean;
  mode: PrompterMode;
  script: string;

  setFontPx: (val: number) => void;
  setColChars: (val: number) => void;
  setMaxWords: (val: number) => void;
  setAnchors: (val: boolean) => void;
  setLeadSec: (val: number) => void;
  setGapSec: (val: number) => void;
  setTempo: (val: number) => void;
  setMirror: (val: boolean) => void;
  setMode: (mode: PrompterMode) => void;
  setScript: (script: string) => void;
  resetDefaults: () => void;
}

export const PROMPTER_DEFAULTS = {
  fontPx: 56,
  colChars: 18,
  maxWords: 3,
  anchors: true,
  leadSec: 2,
  gapSec: 1.5,
  tempo: 1,
  mirror: false,
  mode: "voice" as PrompterMode,
  script: "",
};

export const PROMPTER_BOUNDS = {
  fontPx: { min: 24, max: 160 },
  colChars: { min: 10, max: 40 },
  maxWords: { min: 2, max: 4 },
  leadSec: { min: 0, max: 5 },
  gapSec: { min: 0, max: 5 },
  tempo: { min: 0.4, max: 3 },
};

function clamp(value: number, min: number, max: number): number {
  if (Number.isNaN(value)) return min;
  return Math.min(Math.max(value, min), max);
}

export const usePrompterStore = create<PrompterState>()(
  persist(
    (set) => ({
      ...PROMPTER_DEFAULTS,

      setFontPx: (val) =>
        set({
          fontPx: Math.round(
            clamp(val, PROMPTER_BOUNDS.fontPx.min, PROMPTER_BOUNDS.fontPx.max),
          ),
        }),

      setColChars: (val) =>
        set({
          colChars: Math.round(
            clamp(
              val,
              PROMPTER_BOUNDS.colChars.min,
              PROMPTER_BOUNDS.colChars.max,
            ),
          ),
        }),

      setMaxWords: (val) =>
        set({
          maxWords: Math.round(
            clamp(
              val,
              PROMPTER_BOUNDS.maxWords.min,
              PROMPTER_BOUNDS.maxWords.max,
            ),
          ),
        }),

      setAnchors: (val) => set({ anchors: Boolean(val) }),

      setLeadSec: (val) =>
        set({
          leadSec: clamp(
            val,
            PROMPTER_BOUNDS.leadSec.min,
            PROMPTER_BOUNDS.leadSec.max,
          ),
        }),

      setGapSec: (val) =>
        set({
          gapSec: clamp(
            val,
            PROMPTER_BOUNDS.gapSec.min,
            PROMPTER_BOUNDS.gapSec.max,
          ),
        }),

      setTempo: (val) =>
        set({
          tempo:
            Math.round(
              clamp(val, PROMPTER_BOUNDS.tempo.min, PROMPTER_BOUNDS.tempo.max) *
                100,
            ) / 100,
        }),

      setMirror: (val) => set({ mirror: Boolean(val) }),

      setMode: (mode) =>
        set({
          mode:
            mode === "auto" || mode === "manual" || mode === "voice"
              ? mode
              : "voice",
        }),

      setScript: (script) => set({ script: String(script) }),

      resetDefaults: () => set({ ...PROMPTER_DEFAULTS }),
    }),
    {
      name: "echo-prompter",
    },
  ),
);
