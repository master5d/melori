import type { PrompterLine } from "./script";

export function progressAt(
  elapsedSec: number,
  wordCount: number,
  lineSec: number,
): number {
  if (wordCount <= 0) return -1;
  if (lineSec <= 0) return wordCount - 1;
  return Math.min(
    Math.max(Math.floor((elapsedSec / lineSec) * wordCount), 0),
    wordCount - 1,
  );
}

export function autoPhase(
  elapsedSec: number,
  dur: number,
  opts: { lead?: number; gap?: number } = {},
): { phase: "lead" | "line" | "gap" | "next"; left: number; lineEl: number } {
  const lead = opts.lead ?? 2;
  const gap = opts.gap ?? 1.5;
  if (elapsedSec < lead)
    return { phase: "lead", left: Math.ceil(lead - elapsedSec), lineEl: 0 };
  const lineEl = elapsedSec - lead;
  if (lineEl < dur) return { phase: "line", left: 0, lineEl };
  if (lineEl < dur + gap) return { phase: "gap", left: 0, lineEl: dur };
  return { phase: "next", left: 0, lineEl: dur };
}

export function durOf(line: PrompterLine, tempo: number): number {
  const words = line.text.trim() ? line.text.trim().split(/\s+/).length : 0;
  return (line.dur ?? Math.max(4, words * 0.45)) * tempo;
}
