import { describe, expect, it } from "vitest";
import {
  dateFromName,
  importSummary,
  isDuplicateImport,
  mediaSegments,
  pickMediaDate,
  previewRow,
  toBase64,
} from "./importLogic";

const t = (key: string, options?: { count?: number }) =>
  `${key}${options?.count === undefined ? "" : `:${options.count}`}`;

describe("archive import logic", () => {
  it("mirrors engine date extraction for media filenames", () => {
    expect(dateFromName("rec_20240314.m4a")).toBe("2024-03-14");
    expect(dateFromName("14.03.2024 client.mp3")).toBe("2024-03-14");
    expect(dateFromName("notes.wav")).toBeNull();
  });

  it("converts echo JSON transcript segments to engine segments", () => {
    expect(
      mediaSegments(
        JSON.stringify({
          segments: [
            { start: 1.25, end: 2.5, text: " hello ", speaker: "Speaker 1" },
            { start: 2.5, end: 3, text: "world" },
          ],
        }),
      ),
    ).toEqual([
      { i: 1, source: "others", start_ms: 1250, end_ms: 2500, text: "hello" },
      { i: 2, source: "others", start_ms: 2500, end_ms: 3000, text: "world" },
    ]);
  });

  it("gathers word-level JSON back into phrases", () => {
    const words = [
      { word: "Мне", start: 0.5, end: 0.7, speaker: null },
      { word: "плохо", start: 0.7, end: 1.0 },
      { word: "спится.", start: 1.0, end: 1.4 },
      { word: "Давно", start: 1.6, end: 1.9 },
      { word: "", start: 1.9, end: 2.0 },
      { word: "так", start: 2.0, end: 2.2 },
      { word: "потом", start: 6.0, end: 6.4 },
    ];
    expect(mediaSegments(JSON.stringify({ words }))).toEqual([
      {
        i: 1,
        source: "others",
        start_ms: 500,
        end_ms: 1400,
        text: "Мне плохо спится.",
      },
      {
        i: 2,
        source: "others",
        start_ms: 1600,
        end_ms: 2200,
        text: "Давно так",
      },
      { i: 3, source: "others", start_ms: 6000, end_ms: 6400, text: "потом" },
    ]);
  });

  it("drops empty segments and caps a phrase of words at 30 seconds", () => {
    expect(
      mediaSegments(
        JSON.stringify({ segments: [{ start: 0, end: 1, text: "  " }] }),
      ),
    ).toEqual([]);
    const words = Array.from({ length: 40 }, (_, k) => ({
      word: "да",
      start: k,
      end: k + 0.5,
    }));
    const phrases = mediaSegments(JSON.stringify({ words }));
    expect(phrases.length).toBe(2);
    expect(phrases[0].end_ms - phrases[0].start_ms).toBeLessThanOrEqual(30000);
  });

  it("picks the recording date like the engine does", () => {
    const today = new Date(2026, 8, 30, 12).getTime();
    const mtime = new Date(2023, 4, 6, 12).getTime();
    expect(
      pickMediaDate("s_2024-03-14.m4a", "2021-01-01", mtime, today),
    ).toEqual({ date: "2024-03-14", source: "name", needsCheck: false });
    expect(pickMediaDate("s.m4a", "2021-01-01", mtime, today)).toEqual({
      date: "2021-01-01",
      source: "media",
      needsCheck: false,
    });
    // a future name and pre-2000 metadata are skipped, the file time needs a check
    expect(
      pickMediaDate("s_2030-01-01.m4a", "1999-12-31", mtime, today),
    ).toEqual({ date: "2023-05-06", source: "mtime", needsCheck: true });
    expect(
      pickMediaDate("s.m4a", null, new Date(2031, 0, 1).getTime(), today),
    ).toBeNull();
  });

  it("recognises the engine's duplicate answer", () => {
    expect(isDuplicateImport("session source was already imported")).toBe(true);
    expect(isDuplicateImport("date is in the future")).toBe(false);
  });

  it("encodes known bytes as base64", () => {
    expect(toBase64(new Uint8Array([0, 1, 2, 254, 255]).buffer)).toBe(
      "AAEC/v8=",
    );
  });

  it("makes duplicate rows inactive", () => {
    const row = previewRow(
      {
        sha256: "abc",
        duplicate: true,
        date: "2024-03-14",
        date_source: "name",
        needs_check: false,
        speakers: { Анна: 2 },
      },
      t,
    );
    expect(row.disabled).toBe(true);
    expect(row.speakers).toEqual([{ name: "Анна", count: 2 }]);
  });

  it("marks dates inferred from mtime for checking", () => {
    const row = previewRow(
      {
        sha256: "abc",
        duplicate: false,
        date: "2024-03-14",
        date_source: "mtime",
        needs_check: true,
        speakers: {},
      },
      t,
    );
    expect(row.needsCheck).toBe(true);
    expect(row.sourceLabel).toBe("consult.memory.import.dateSource.mtime");
  });

  it("uses pluralized session forms in the summary", () => {
    expect(importSummary([{ imported: true }], t)).toContain("1");
    expect(
      importSummary(
        [{ imported: true }, { imported: true }, { imported: true }],
        t,
      ),
    ).toContain("3");
    expect(
      importSummary(
        [
          { imported: true },
          { imported: true },
          { imported: true },
          { imported: true },
          { imported: true },
        ],
        t,
      ),
    ).toContain("5");
  });
});
