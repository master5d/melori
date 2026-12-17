import { describe, expect, it } from "vitest";
import {
  advance,
  createAlign,
  lineDone,
  normalizeToken,
  tokenSimilar,
} from "./align";

describe("normalizeToken / tokenSimilar", () => {
  it("сохраняет кириллицу и схлопывает повторы", () => {
    expect(normalizeToken("Привееет-123!")).toBe("привет123");
  });
  it("принимает небольшую ошибку ASR", () => {
    expect(tokenSimilar("receipts", "receits")).toBe(true);
    expect(tokenSimilar("agents", "humans")).toBe(false);
  });
});

describe("advance", () => {
  it("не откатывает курсор при передумавшем preview", () => {
    const words = ["hi", "i'm", "sasha", "i", "build"];
    const first = advance(
      createAlign(words),
      words,
      "",
      "hi i'm sasha i build",
    );
    const second = advance(first, words, "", "hi i'm");
    expect(second.cursor).toBe(first.cursor);
  });
  it("пропускает слова в пределах окна", () => {
    const words = "every agent has a human sponsor".split(" ");
    const state = advance(
      createAlign(words),
      words,
      "every agent human sponsor",
      "",
    );
    expect(state.cursor).toBe(6);
    expect(state.matched).toEqual([true, true, false, false, true, true]);
  });
  it("не засчитывает повтор одного слова дважды", () => {
    const words = ["agent", "agent"];
    const state = advance(createAlign(words), words, "agent", "");
    expect(state.matched).toEqual([true, false]);
  });
  it("старые токены не цепляют похожие слова дальше по реплике (скан с нуля)", () => {
    const words = "hi i'm sasha i build a lab where agents work".split(" ");
    const first = advance(
      createAlign(words),
      words,
      "",
      "hi i'm sasha i build",
    );
    expect(first.cursor).toBe(5);
    // транскрипт вырос на одно слово; раньше повторный проход от курсора зацеплял бы «i» ≈ «a»
    const second = advance(first, words, "hi i'm sasha i build", "a");
    expect(second.cursor).toBe(6);
    expect(second.matched.slice(5)).toEqual([true, false, false, false, false]);
  });
  it("короткие токены сверяются только точно", () => {
    expect(tokenSimilar("i", "a")).toBe(false);
    expect(tokenSimilar("a", "a")).toBe(true);
  });
  it("остаётся идемпотентным", () => {
    const words = ["one", "two"];
    const first = advance(createAlign(words), words, "one two", "");
    expect(advance(first, words, "one two", "")).toEqual(first);
  });
  it("не дёргается при закрытии preview", () => {
    const words = ["hello", "world"];
    const first = advance(createAlign(words), words, "hello", "world");
    expect(advance(first, words, "hello world", "").cursor).toBe(first.cursor);
  });
});

describe("lineDone", () => {
  it("требует последнее слово", () => {
    const words = "one two three four five".split(" ");
    expect(
      lineDone({ cursor: 4, matched: [true, true, true, true, false] }, words),
    ).toBe(false);
    expect(
      lineDone({ cursor: 5, matched: [true, true, true, true, true] }, words),
    ).toBe(true);
  });
  it("учитывает threshold", () => {
    expect(
      lineDone(
        { cursor: 4, matched: [true, true, true, true, false] },
        ["a", "b", "c", "d", "e"],
        { threshold: 0.8 },
      ),
    ).toBe(false);
  });
});
