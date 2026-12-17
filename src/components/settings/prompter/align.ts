export interface AlignState {
  cursor: number;
  matched: boolean[];
}

/** Сохраняем кириллицу, потому что сценарий может быть русским. */
export function normalizeToken(w: string): string {
  return String(w)
    .toLocaleLowerCase()
    .replace(/[^a-zа-яё0-9]/gi, "")
    .replace(/(.)\1+/gu, "$1");
}

function distance(a: string, b: string): number {
  const previous = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const current = [i];
    for (let j = 1; j <= b.length; j++)
      current[j] = Math.min(
        previous[j] + 1,
        current[j - 1] + 1,
        previous[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1),
      );
    for (let j = 0; j <= b.length; j++) previous[j] = current[j];
  }
  return previous[b.length];
}

export function tokenSimilar(a: string, b: string): boolean {
  const x = normalizeToken(a);
  const y = normalizeToken(b);
  if (!x || !y) return false;
  if (x === y) return true;
  // Токены в 1–2 знака («i», «a», «он») — только точно: допуск в одну правку делал бы их все равными
  if (x.length <= 2 || y.length <= 2) return false;
  const d = distance(x, y);
  return Math.max(x.length, y.length) <= 4
    ? d <= 1
    : 1 - d / Math.max(x.length, y.length) >= 0.72;
}

export function createAlign(words: string[]): AlignState {
  return { cursor: 0, matched: words.map(() => false) };
}

export function advance(
  state: AlignState,
  words: string[],
  committed: string,
  preview: string,
  opts: { skip?: number } = {},
): AlignState {
  const matched = state.matched.slice(0, words.length);
  while (matched.length < words.length) matched.push(false);
  // Транскрипт — с начала реплики, поэтому скан всегда с нуля: старые токены уже «отработали»
  // на своих словах и не пойдут искать похожие дальше по тексту. Монотонность даёт max() в конце.
  let cursor = 0;
  const tokens = `${committed} ${preview}`
    .split(/\s+/)
    .map(normalizeToken)
    .filter(Boolean);
  for (const token of tokens) {
    const end = Math.min(words.length - 1, cursor + (opts.skip ?? 2));
    let found = -1;
    for (let index = cursor; index <= end; index++) {
      if (tokenSimilar(token, words[index])) {
        found = index;
        break;
      }
    }
    if (found >= 0) {
      matched[found] = true;
      cursor = found + 1;
    }
  }
  return {
    cursor: Math.max(state.cursor, cursor),
    matched: state.matched.map((value, i) => value || matched[i] === true),
  };
}

export function lineDone(
  state: AlignState,
  words: string[],
  opts: { threshold?: number } = {},
): boolean {
  if (!words.length) return false;
  const heard = state.matched.slice(0, words.length).filter(Boolean).length;
  return (
    state.cursor === words.length ||
    (heard / words.length >= (opts.threshold ?? 0.8) &&
      state.matched[words.length - 1] === true)
  );
}
