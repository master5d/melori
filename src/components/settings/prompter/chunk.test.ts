import { describe, expect, it } from "vitest";
import { chunkWords, wordAnchor } from "./chunk";

describe("chunkWords", () => {
  it("закрывает группу на пунктуации", () => {
    const words = "Hi, I'm Sasha. I build a lab".split(" ");
    expect(chunkWords(words)[0]).toEqual([0]);
    expect(chunkWords(words).flat()).toEqual(words.map((_, index) => index));
  });
  it("ограничивает число слов", () => {
    expect(
      chunkWords(["one", "two", "three", "four"], { maxWords: 2 }),
    ).toEqual([
      [0, 1],
      [2, 3],
    ]);
  });
  it("ограничивает ширину", () => {
    expect(chunkWords(["longword", "another"], { maxChars: 10 })).toEqual([
      [0],
      [1],
    ]);
  });
});

describe("wordAnchor", () => {
  it("делит первые 40 процентов букв", () => {
    expect(wordAnchor("facilitating")).toEqual(["facil", "itating"]);
  });
  it("оставляет внешнюю пунктуацию в голове и хвосте", () => {
    expect(wordAnchor('"receipts."')).toEqual(['"rec', 'eipts."']);
  });
  it("не меняет знак без букв", () => {
    expect(wordAnchor("—")).toEqual(["—", ""]);
  });
});
