import { describe, expect, it } from "vitest";
import {
  groupNames,
  namesErrorMessage,
  setNameStatus,
  validateManualName,
} from "./namesLogic";
import type { NameEntry } from "../api";

const entry = (status: NameEntry["status"], real = "Анна"): NameEntry => ({
  real,
  kind: "person",
  label: "⟦Человек-1⟧",
  forms: [real],
  status,
});

describe("namesLogic", () => {
  it("groups candidates first without changing labels", () => {
    const result = groupNames([
      entry("confirmed"),
      entry("candidate"),
      entry("ignored"),
    ]);
    expect(result.candidate).toHaveLength(1);
    expect(result.confirmed[0].label).toBe("⟦Человек-1⟧");
  });
  it("toggles status without changing the stable label", () => {
    expect(setNameStatus(entry("candidate"), "confirmed")).toEqual({
      ...entry("candidate"),
      status: "confirmed",
    });
  });
  it("requires a nonempty manual name and kind", () => {
    expect(validateManualName(" ", "person")).toBe("name_required");
    expect(validateManualName("Анна", "person")).toBeNull();
  });
  it("turns names_unavailable into the fail-closed message", () => {
    const t = (key: string) => `t:${key}`;
    expect(namesErrorMessage(new Error("names_unavailable"), t)).toBe(
      "t:consult.names.unavailable",
    );
    expect(namesErrorMessage(new Error("other"), t)).toBe("other");
  });
});
