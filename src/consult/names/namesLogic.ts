import type { NameEntry } from "../api";

export function groupNames(
  entries: NameEntry[],
): Record<NameEntry["status"], NameEntry[]> {
  return {
    candidate: entries.filter((entry) => entry.status === "candidate"),
    confirmed: entries.filter((entry) => entry.status === "confirmed"),
    ignored: entries.filter((entry) => entry.status === "ignored"),
  };
}

export function setNameStatus(
  entry: NameEntry,
  status: NameEntry["status"],
): NameEntry {
  return { ...entry, status };
}

export function validateManualName(
  real: string,
  kind: NameEntry["kind"],
): string | null {
  if (!real.trim()) return "name_required";
  if (!kind) return "kind_required";
  return null;
}

export function namesErrorMessage(
  error: unknown,
  t: (key: string) => string,
): string {
  if (error instanceof Error && error.message === "names_unavailable") {
    return t("consult.names.unavailable");
  }
  return error instanceof Error ? error.message : String(error);
}
