export interface ImportLine {
  speaker: string | null;
  start_ms?: number | null;
  text: string;
}

export interface ImportSegment {
  i: number;
  source: string;
  start_ms: number;
  end_ms: number;
  text: string;
}

export interface ImportPreview {
  sha256: string;
  duplicate: boolean;
  date: string;
  date_source: string;
  needs_check: boolean;
  speakers: Record<string, number>;
  lines?: ImportLine[];
  kind?: string;
  segments?: ImportSegment[];
}

export interface PreviewRow {
  date: string;
  sourceLabel: string;
  needsCheck: boolean;
  disabled: boolean;
  speakers: { name: string; count: number }[];
}

type Translator = (key: string, options?: { count?: number }) => string;

const DATE_PATTERNS = [
  /(?<!\d)(\d{4})[-_](\d{2})[-_](\d{2})(?!\d)/,
  /(?<!\d)(\d{4})(\d{2})(\d{2})(?!\d)/,
  /(?<!\d)(\d{2})[.-](\d{2})[.-](\d{4})(?!\d)/,
];

export function dateFromName(name: string): string | null {
  const basename = name.split(/[\\/]/).pop() ?? name;
  for (const pattern of DATE_PATTERNS) {
    const match = basename.match(pattern);
    if (!match) continue;
    const values = match.slice(1).map(Number);
    const [year, month, day] =
      values[0] < 1000 ? [values[2], values[1], values[0]] : values;
    const candidate = new Date(Date.UTC(year, month - 1, day));
    if (
      candidate.getUTCFullYear() === year &&
      candidate.getUTCMonth() === month - 1 &&
      candidate.getUTCDate() === day
    ) {
      return `${year.toString().padStart(4, "0")}-${month.toString().padStart(2, "0")}-${day.toString().padStart(2, "0")}`;
    }
    return null;
  }
  return null;
}

interface TimedText {
  start?: number;
  end?: number;
  text?: string;
  word?: string;
}

/** A pause this long (s), a sentence end, or this span (s) closes a phrase of words. */
const WORD_GAP_S = 1.5;
const PHRASE_MAX_S = 30;

/**
 * The file transcriber answers `format: "json"` in one of two shapes:
 * `{segments: [...]}`, or word-level `{words: [...]}` when the engine gives
 * word timings. Words are gathered back into phrases. Every line is the
 * client's: a recording carries no speaker separation.
 */
export function mediaSegments(json: string): ImportSegment[] {
  const parsed = JSON.parse(json) as {
    segments?: TimedText[];
    words?: TimedText[];
  };
  const pieces: { start: number; end: number; text: string }[] = [];
  if (parsed.segments) {
    for (const segment of parsed.segments) {
      const start = segment.start ?? 0;
      pieces.push({
        start,
        end: segment.end ?? start,
        text: (segment.text ?? "").trim(),
      });
    }
  } else if (parsed.words) {
    type Phrase = { start: number; end: number; words: string[] };
    let phrase: Phrase | null = null;
    const flush = (done: { start: number; end: number; words: string[] }) =>
      pieces.push({
        start: done.start,
        end: done.end,
        text: done.words.join(" "),
      });
    for (const word of parsed.words) {
      const text = (word.word ?? word.text ?? "").trim();
      if (!text) continue;
      const open: Phrase | null = phrase;
      const start = word.start ?? open?.end ?? 0;
      const end = word.end ?? start;
      const joins: boolean =
        open !== null &&
        start - open.end < WORD_GAP_S &&
        end - open.start <= PHRASE_MAX_S;
      if (open && !joins) flush(open);
      const next: Phrase =
        joins && open
          ? { start: open.start, end, words: [...open.words, text] }
          : { start, end, words: [text] };
      if (/[.!?…]["»”)]?$/.test(text)) {
        flush(next);
        phrase = null;
      } else {
        phrase = next;
      }
    }
    if (phrase) flush(phrase);
  }
  return pieces
    .filter((piece) => piece.text)
    .map((piece, index) => ({
      i: index + 1,
      source: "others",
      start_ms: Math.round(piece.start * 1000),
      end_ms: Math.round(piece.end * 1000),
      text: piece.text,
    }));
}

function localIsoDate(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/**
 * The engine's `pick_date` for a recording: file name → recording metadata →
 * file modification time, skipping dates before 2000 or after today. Only the
 * modification time needs a check by eye. `null` — no usable date.
 */
export function pickMediaDate(
  name: string,
  mediaCreated: string | null,
  mtimeMs: number,
  todayMs: number = Date.now(),
): { date: string; source: string; needsCheck: boolean } | null {
  const today = localIsoDate(todayMs);
  const candidates: [string, string | null][] = [
    ["name", dateFromName(name)],
    ["media", mediaCreated],
    ["mtime", localIsoDate(mtimeMs)],
  ];
  for (const [source, value] of candidates) {
    if (!value || !/^\d{4}-\d{2}-\d{2}$/.test(value)) continue;
    if (value < "2000-01-01" || value > today) continue;
    return { date: value, source, needsCheck: source === "mtime" };
  }
  return null;
}

/** The engine answers a second import of the same source with this detail. */
export function isDuplicateImport(message: string): boolean {
  return message.includes("already imported");
}

/** Convert arbitrary file bytes without decoding them as text first. */
export function toBase64(buf: ArrayBuffer): string {
  const bytes = new Uint8Array(buf);
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary);
}

export function previewRow(p: ImportPreview, t: Translator): PreviewRow {
  const sourceKey = p.date_source || "mtime";
  return {
    date: p.date,
    sourceLabel: t(`consult.memory.import.dateSource.${sourceKey}`),
    needsCheck: p.needs_check,
    disabled: p.duplicate,
    speakers: Object.entries(p.speakers ?? {}).map(([name, count]) => ({
      name,
      count,
    })),
  };
}

export function importSummary(
  results: { imported?: boolean; duplicate?: boolean }[],
  t: Translator,
): string {
  const imported = results.filter((result) => result.imported).length;
  const skipped = results.filter(
    (result) => result.duplicate || result.imported === false,
  ).length;
  return `${t("consult.memory.import.summaryImported", { count: imported })}; ${t("consult.memory.import.summarySkipped", { count: skipped })}`;
}
