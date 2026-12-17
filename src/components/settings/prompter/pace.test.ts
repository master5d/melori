import { describe, expect, it } from "vitest";
import { autoPhase, durOf, progressAt } from "./pace";

describe("progressAt", () => {
  it("двигается равномерно и держится на последнем слове", () => {
    expect(progressAt(0, 10, 10)).toBe(0);
    expect(progressAt(5, 10, 10)).toBe(5);
    expect(progressAt(99, 10, 10)).toBe(9);
    expect(progressAt(1, 0, 10)).toBe(-1);
  });
});

describe("autoPhase", () => {
  it("проходит lead, line, gap и next", () => {
    expect(autoPhase(0.5, 8)).toEqual({ phase: "lead", left: 2, lineEl: 0 });
    expect(autoPhase(2, 8).phase).toBe("line");
    expect(autoPhase(10.5, 8).phase).toBe("gap");
    expect(autoPhase(11.6, 8).phase).toBe("next");
  });
  it("уважает собственные lead и gap", () => {
    expect(autoPhase(1, 3, { lead: 1, gap: 2 })).toEqual({
      phase: "line",
      left: 0,
      lineEl: 0,
    });
  });
});

describe("durOf", () => {
  it("использует явную длительность и tempo", () => {
    expect(
      durOf({ id: "L01", t: "", text: "one", broll: "", dur: 8 }, 1.5),
    ).toBe(12);
  });
  it("оценивает короткую реплику минимум в четыре секунды", () => {
    expect(
      durOf({ id: "L01", t: "", text: "one", broll: "", dur: null }, 1),
    ).toBe(4);
  });
});
