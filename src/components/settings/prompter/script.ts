export interface PrompterLine {
  id: string;
  t: string;
  text: string;
  broll: string;
  dur: number | null;
}

function cell(value: string): string {
  return value.trim().replace(/\\\|/g, "|");
}

/** Строгая форма нужна, чтобы чужие таблицы ниже сценария не стали репликами. */
export function parseScriptTable(markdown: string): PrompterLine[] {
  const rows = String(markdown)
    .split(/\r?\n/)
    .filter((line) => /^\s*\|/.test(line))
    .map((line) =>
      line
        .trim()
        .replace(/^\||\|$/g, "")
        .split("|")
        .map(cell),
    );
  const isHeader = (row: string[]): boolean =>
    row.length >= 5 &&
    /^id$/i.test(row[0]) &&
    /^t$/i.test(row[1]) &&
    /dur/i.test(row[4]);
  const header = rows.findIndex(isHeader);
  if (header < 0) throw new Error("в сценарии нет таблицы с заголовком");

  const lines: PrompterLine[] = [];
  const seen = new Set<string>();
  for (const row of rows.slice(header + 1)) {
    if (row.every((value) => /^:?-+:?$/.test(value))) continue;
    if (row.length < 5) continue;
    if (isHeader(row)) break;
    const id = row[0];
    if (!/^[A-Za-z]\d{2,}$/.test(id)) continue;
    if (seen.has(id)) throw new Error(`дубль реплики ${id}`);
    seen.add(id);
    const duration = /^(\d+(?:\.\d+)?)\s*s?$/i.exec(row[4]);
    lines.push({
      id,
      t: row[1],
      text: row[2],
      broll: row[3],
      dur: duration ? Number(duration[1]) : null,
    });
  }
  if (!lines.length) throw new Error("таблица реплик пуста");
  return lines;
}

interface SourceLine {
  n?: unknown;
  id?: unknown;
  t?: unknown;
  text?: unknown;
  en?: unknown;
  ru?: unknown;
  scene?: unknown;
  broll?: unknown;
  dur?: unknown;
}

/** Мягко принимает оба формата lf-pull-lines, но отбрасывает нечитабельные строки. */
export function fromLinesJson(json: unknown): PrompterLine[] {
  const source = Array.isArray(json)
    ? json
    : typeof json === "object" &&
        json !== null &&
        Array.isArray((json as { lines?: unknown }).lines)
      ? (json as { lines: unknown[] }).lines
      : null;
  if (!source?.length) throw new Error("lines.json: нет массива lines");

  return source.map((item, index) => {
    if (typeof item !== "object" || item === null)
      throw new Error(`lines.json: реплика ${index + 1} неверна`);
    const line = item as SourceLine;
    const n = Number.isInteger(line.n) ? (line.n as number) : index + 1;
    const text =
      (typeof line.text === "string"
        ? line.text
        : typeof line.en === "string"
          ? line.en
          : ""
      ).trim() || (typeof line.ru === "string" ? line.ru : "").trim();
    if (!text) throw new Error(`lines.json: реплика ${n} без текста`);
    const id =
      typeof line.id === "string" ? line.id : `L${String(n).padStart(2, "0")}`;
    return {
      id,
      t: typeof line.t === "string" ? line.t : "",
      text,
      broll:
        typeof line.scene === "string"
          ? line.scene
          : typeof line.broll === "string"
            ? line.broll
            : "",
      dur:
        typeof line.dur === "number" && Number.isFinite(line.dur)
          ? line.dur
          : null,
    };
  });
}

export function parseScript(src: string): PrompterLine[] {
  try {
    return fromLinesJson(JSON.parse(src) as unknown);
  } catch (error) {
    if (error instanceof SyntaxError) return parseScriptTable(src);
    throw error;
  }
}
