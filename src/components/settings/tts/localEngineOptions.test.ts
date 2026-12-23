import { describe, expect, it } from "vitest";
import {
  DEFAULT_KITTEN_VOICE,
  KITTEN_VOICES,
  LOCAL_ENGINES,
  SUPERTONIC_VOICES,
  showKittenVoice,
  showSupertonicVoice,
} from "./localEngineOptions";

describe("localEngineOptions", () => {
  it("has exactly two engines with supertonic first", () => {
    expect(LOCAL_ENGINES).toEqual(["supertonic", "piper"]);
  });

  it("has ten voices M1..F5", () => {
    expect(SUPERTONIC_VOICES).toHaveLength(10);
    expect(SUPERTONIC_VOICES).toContain("M1");
    expect(SUPERTONIC_VOICES).toContain("F5");
  });

  it("shows voice dropdown only for supertonic", () => {
    expect(showSupertonicVoice("supertonic")).toBe(true);
    expect(showSupertonicVoice("piper")).toBe(false);
    expect(showSupertonicVoice(undefined)).toBe(true); // default is supertonic
  });

  it("has eight kitten voices including the default", () => {
    expect(KITTEN_VOICES).toHaveLength(8);
    expect(KITTEN_VOICES).toContain("expr-voice-2-m");
    expect(KITTEN_VOICES).toContain("expr-voice-5-f");
    expect(KITTEN_VOICES).toContain(DEFAULT_KITTEN_VOICE);
  });

  it("shows kitten voice dropdown only for kitten", () => {
    expect(showKittenVoice("kitten")).toBe(true);
    expect(showKittenVoice("supertonic")).toBe(false);
    expect(showKittenVoice("piper")).toBe(false);
    expect(showKittenVoice(undefined)).toBe(false); // default is supertonic
    expect(showSupertonicVoice("kitten")).toBe(false);
  });
});
