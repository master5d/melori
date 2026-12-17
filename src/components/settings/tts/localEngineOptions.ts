export const LOCAL_ENGINES = ["supertonic", "piper"] as const;
export type LocalEngine = (typeof LOCAL_ENGINES)[number];

export const SUPERTONIC_VOICES = [
  "M1",
  "M2",
  "M3",
  "M4",
  "M5",
  "F1",
  "F2",
  "F3",
  "F4",
  "F5",
] as const;

/** Upstream KittenTTS voice ids; mirrors echo_config::KITTEN_VOICES. */
export const KITTEN_VOICES = [
  "expr-voice-2-m",
  "expr-voice-2-f",
  "expr-voice-3-m",
  "expr-voice-3-f",
  "expr-voice-4-m",
  "expr-voice-4-f",
  "expr-voice-5-m",
  "expr-voice-5-f",
] as const;

export const DEFAULT_KITTEN_VOICE = "expr-voice-3-m";

/** Voice picker is Supertonic-specific; default engine is supertonic. */
export function showSupertonicVoice(engine: string | undefined): boolean {
  return (engine ?? "supertonic") === "supertonic";
}

/** Kitten voice picker appears only when the kitten engine is selected. */
export function showKittenVoice(engine: string | undefined): boolean {
  return engine === "kitten";
}
