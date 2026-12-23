export function chunkWords(
  words: string[],
  opts: { maxWords?: number; maxChars?: number } = {},
): number[][] {
  const maxWords = opts.maxWords ?? 3;
  const maxChars = opts.maxChars ?? 18;
  const groups: number[][] = [];
  let current: number[] = [];
  let length = 0;
  const flush = (): void => {
    if (current.length) groups.push(current);
    current = [];
    length = 0;
  };
  words.forEach((word, index) => {
    const nextLength = length ? length + 1 + word.length : word.length;
    if (current.length && (current.length >= maxWords || nextLength > maxChars))
      flush();
    current.push(index);
    length = length ? length + 1 + word.length : word.length;
    if (/[,.;:!?—–]$/.test(word) || /^[—–]$/.test(word)) flush();
  });
  flush();
  return groups;
}

export function wordAnchor(word: string): [string, string] {
  const match = /^([^A-Za-zÀ-ÿА-яЁё]*)([A-Za-zÀ-ÿА-яЁё]+)(.*)$/.exec(word);
  if (!match) return [word, ""];
  const headLength = Math.max(1, Math.round(match[2].length * 0.4));
  return [
    match[1] + match[2].slice(0, headLength),
    match[2].slice(headLength) + match[3],
  ];
}
