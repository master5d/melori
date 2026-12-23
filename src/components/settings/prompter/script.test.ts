import { describe, expect, it } from "vitest";
import { fromLinesJson, parseScript, parseScriptTable } from "./script";

const MD = `| id | t | Реплика | B-roll | dur |
|---|---|---|---|---|
| L01 | 0:00 | Hi, I'm Maria. | circle | 8s |`;

describe("parseScriptTable", () => {
  it("берёт строки и переводит dur в секунды", () => {
    expect(parseScriptTable(MD)[0]).toEqual({
      id: "L01",
      t: "0:00",
      text: "Hi, I'm Maria.",
      broll: "circle",
      dur: 8,
    });
  });
  it("отбрасывает чужую таблицу и требует сценарий", () => {
    expect(() => parseScriptTable("| name | value |\n| x | y |\n")).toThrow(
      /таблиц/,
    );
  });
  it("отказывает на дубле id", () => {
    expect(() =>
      parseScriptTable(`${MD}\n| L01 | 0:08 | again | - | 2s |`),
    ).toThrow(/дубль/);
  });
});

describe("fromLinesJson", () => {
  it("выбирает en, а затем ru", () => {
    expect(
      fromLinesJson({
        lines: [
          { n: 1, en: "hello", ru: "привет" },
          { n: 2, en: "", ru: "мир" },
        ],
      }).map((line) => line.text),
    ).toEqual(["hello", "мир"]);
  });
  it("принимает массив и создаёт id", () => {
    expect(fromLinesJson([{ n: 3, text: "three" }])[0].id).toBe("L03");
  });
  it("автоопределяет JSON и markdown", () => {
    expect(
      parseScript(JSON.stringify({ lines: [{ n: 1, en: "json" }] }))[0].text,
    ).toBe("json");
    expect(parseScript(MD)[0].id).toBe("L01");
  });
});
