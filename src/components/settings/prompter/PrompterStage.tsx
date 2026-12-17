import React, {
  useEffect,
  useState,
  useRef,
  useCallback,
  useLayoutEffect,
} from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Play,
  Pause,
  SkipBack,
  SkipForward,
  RotateCcw,
  X,
  Volume2,
  Clock,
  Mic,
  Gauge,
  Minus,
  Plus,
} from "lucide-react";
import { usePrompterStore } from "@/stores/prompterStore";
import type { PrompterLine } from "./script";
import { chunkWords, wordAnchor } from "./chunk";
import { advance, lineDone, createAlign, type AlignState } from "./align";
import { autoPhase, progressAt, durOf } from "./pace";

interface PrompterStageProps {
  lines: PrompterLine[];
  onClose: () => void;
  initialLineIndex?: number;
}

interface PrompterUpdatePayload {
  committed: string;
  preview: string;
  elapsed_ms: number;
}

export const PrompterStage: React.FC<PrompterStageProps> = ({
  lines,
  onClose,
  initialLineIndex = 0,
}) => {
  const { t } = useTranslation();
  const {
    fontPx,
    colChars,
    maxWords,
    anchors,
    leadSec,
    gapSec,
    tempo,
    mirror,
    mode,
    setFontPx,
    setColChars,
    setAnchors,
    setTempo,
    setMirror,
    setMode,
  } = usePrompterStore();

  const [lineIndex, setLineIndex] = useState(() =>
    Math.min(Math.max(initialLineIndex, 0), Math.max(0, lines.length - 1)),
  );
  const [isPaused, setIsPaused] = useState(true);
  const [sttStatus, setSttStatus] = useState<"waiting" | "listening">(
    "waiting",
  );
  const [sttError, setSttError] = useState<string | null>(null);
  const [clockStr, setClockStr] = useState("");
  const [leadCount, setLeadCount] = useState<number | null>(null);
  const [translateY, setTranslateY] = useState(0);

  const currentLine = lines[lineIndex] ?? {
    id: "L01",
    t: "",
    text: "",
    broll: "",
    dur: null,
  };
  const words = currentLine.text.trim()
    ? currentLine.text.trim().split(/\s+/)
    : [];
  const groups = chunkWords(words, { maxWords, maxChars: colChars });

  const [alignState, setAlignState] = useState<AlignState>(() =>
    createAlign(words),
  );

  const baseCommittedLenRef = useRef(0);
  const latestCommittedRef = useRef("");
  const wordsRef = useRef(words);
  wordsRef.current = words;
  const lineIndexRef = useRef(lineIndex);
  lineIndexRef.current = lineIndex;
  const isPausedRef = useRef(isPaused);
  isPausedRef.current = isPaused;
  const linesRef = useRef(lines);
  linesRef.current = lines;

  const prevTranslateYRef = useRef<number | null>(null);
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const rowsContainerRef = useRef<HTMLDivElement | null>(null);
  const rowRefs = useRef<(HTMLDivElement | null)[]>([]);

  const lineStartTimeRef = useRef<number>(Date.now());
  const nextLineTimerRef = useRef<number | null>(null);
  const pausedAtRef = useRef<number | null>(null);

  // Пауза замораживает часы auto/manual: иначе после resume реплика прыгала бы вперёд
  // на длину паузы. Таймер «следующая реплика» на размонтировании тоже снимаем.
  useEffect(() => {
    if (isPaused) {
      pausedAtRef.current = Date.now();
    } else if (pausedAtRef.current !== null) {
      lineStartTimeRef.current += Date.now() - pausedAtRef.current;
      pausedAtRef.current = null;
    }
  }, [isPaused]);
  useEffect(() => {
    return () => {
      if (nextLineTimerRef.current) {
        window.clearTimeout(nextLineTimerRef.current);
        nextLineTimerRef.current = null;
      }
    };
  }, []);

  // Clock in header
  useEffect(() => {
    const updateTime = () => {
      const now = new Date();
      setClockStr(now.toLocaleTimeString());
    };
    updateTime();
    const timer = setInterval(updateTime, 1000);
    return () => clearInterval(timer);
  }, []);

  // Reset line state when changing lines
  const switchLine = useCallback(
    (newIndex: number) => {
      if (nextLineTimerRef.current) {
        clearTimeout(nextLineTimerRef.current);
        nextLineTimerRef.current = null;
      }
      const target = Math.min(Math.max(newIndex, 0), lines.length - 1);
      setLineIndex(target);
      const nextWords = lines[target]?.text.trim()
        ? lines[target].text.trim().split(/\s+/)
        : [];
      setAlignState(createAlign(nextWords));
      baseCommittedLenRef.current = latestCommittedRef.current.length;
      lineStartTimeRef.current = Date.now();
      setLeadCount(null);
      prevTranslateYRef.current = null;
    },
    [lines],
  );

  const handleNextLine = useCallback(() => {
    if (lineIndexRef.current < linesRef.current.length - 1) {
      switchLine(lineIndexRef.current + 1);
    } else {
      setIsPaused(true);
    }
  }, [switchLine]);

  const handlePrevLine = useCallback(() => {
    if (lineIndexRef.current > 0) {
      switchLine(lineIndexRef.current - 1);
    }
  }, [switchLine]);

  const handleRestart = useCallback(() => {
    switchLine(0);
  }, [switchLine]);

  // STT Voice lifecycle
  useEffect(() => {
    if (mode !== "voice") return;

    let unlistenFn: (() => void) | null = null;
    let isCancelled = false;

    if (!isPaused) {
      // Каждый prompter_start — новая сессия бэкенда, committed начинается с пустой
      // строки; база прошлой сессии давала бы пустой срез и курсор замирал бы.
      baseCommittedLenRef.current = 0;
      latestCommittedRef.current = "";
      // Язык сценария, а не настроек диктовки: кириллица → ru, иначе en.
      const language = /[\u0400-\u04ff]/.test(
        linesRef.current.map((l) => l.text).join(" "),
      )
        ? "ru"
        : "en";
      invoke("prompter_start", { language })
        .then(() => {
          if (!isCancelled) {
            // Рекордер отдаёт только кадры с речью: до первых слов событий не будет,
            // поэтому «слушаю» ставим сразу, а не по первому событию.
            setSttStatus("listening");
            setSttError(null);
          }
        })
        .catch((err) => {
          if (!isCancelled) {
            setSttError(typeof err === "string" ? err : JSON.stringify(err));
          }
        });

      listen<PrompterUpdatePayload>("prompter-update", (event) => {
        if (isCancelled) return;
        setSttStatus("listening");
        const { committed, preview } = event.payload;
        latestCommittedRef.current = committed;
        const lineCommitted = committed.slice(baseCommittedLenRef.current);

        setAlignState((prev) => {
          const next = advance(prev, wordsRef.current, lineCommitted, preview);
          if (lineDone(next, wordsRef.current)) {
            if (!nextLineTimerRef.current) {
              nextLineTimerRef.current = window.setTimeout(() => {
                nextLineTimerRef.current = null;
                handleNextLine();
              }, 300);
            }
          }
          return next;
        });
      }).then((unlisten) => {
        if (isCancelled) unlisten();
        else unlistenFn = unlisten;
      });
    } else {
      invoke("prompter_stop").catch(() => {});
    }

    return () => {
      isCancelled = true;
      if (unlistenFn) unlistenFn();
      invoke("prompter_stop").catch(() => {});
    };
  }, [mode, isPaused, handleNextLine]);

  // Auto mode timer ticker
  useEffect(() => {
    if (mode !== "auto" || isPaused) {
      setLeadCount(null);
      return;
    }

    const interval = setInterval(() => {
      const elapsedSec = (Date.now() - lineStartTimeRef.current) / 1000;
      const dur = durOf(currentLine, tempo);
      const phaseData = autoPhase(elapsedSec, dur, {
        lead: leadSec,
        gap: gapSec,
      });

      if (phaseData.phase === "lead") {
        setLeadCount(phaseData.left);
      } else {
        setLeadCount(null);
      }

      if (phaseData.phase === "line") {
        const curIdx = progressAt(
          phaseData.lineEl,
          wordsRef.current.length,
          dur,
        );
        setAlignState((prev) => {
          if (prev.cursor === curIdx + 1) return prev;
          const nextMatched = [...prev.matched];
          for (let i = 0; i <= curIdx; i++) nextMatched[i] = true;
          return {
            cursor: curIdx + 1,
            matched: nextMatched,
          };
        });
      } else if (phaseData.phase === "gap") {
        setAlignState({
          cursor: wordsRef.current.length,
          matched: wordsRef.current.map(() => true),
        });
      } else if (phaseData.phase === "next") {
        handleNextLine();
      }
    }, 50);

    return () => clearInterval(interval);
  }, [mode, isPaused, currentLine, tempo, leadSec, gapSec, handleNextLine]);

  // Manual mode timer ticker
  useEffect(() => {
    if (mode !== "manual" || isPaused) return;

    const interval = setInterval(() => {
      const elapsedSec = (Date.now() - lineStartTimeRef.current) / 1000;
      const dur = durOf(currentLine, tempo);
      const curIdx = progressAt(elapsedSec, wordsRef.current.length, dur);

      setAlignState((prev) => {
        if (prev.cursor === curIdx + 1) return prev;
        const nextMatched = [...prev.matched];
        for (let i = 0; i <= curIdx; i++) nextMatched[i] = true;
        return {
          cursor: curIdx + 1,
          matched: nextMatched,
        };
      });

      if (curIdx >= wordsRef.current.length - 1) {
        if (!nextLineTimerRef.current) {
          nextLineTimerRef.current = window.setTimeout(() => {
            nextLineTimerRef.current = null;
            handleNextLine();
          }, 300);
        }
      }
    }, 50);

    return () => clearInterval(interval);
  }, [mode, isPaused, currentLine, tempo, handleNextLine]);

  // Keyboard navigation & controls
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLTextAreaElement
      ) {
        return;
      }

      if (e.code === "Space") {
        e.preventDefault();
        setIsPaused((p) => !p);
      } else if (e.code === "ArrowRight" || e.code === "KeyJ") {
        e.preventDefault();
        handleNextLine();
      } else if (e.code === "ArrowLeft" || e.code === "KeyK") {
        e.preventDefault();
        handlePrevLine();
      } else if (e.code === "KeyR") {
        e.preventDefault();
        handleRestart();
      } else if (e.key === "+" || e.key === "=") {
        e.preventDefault();
        setFontPx(fontPx + 4);
      } else if (e.key === "-") {
        e.preventDefault();
        setFontPx(fontPx - 4);
      } else if (e.key === "[") {
        e.preventDefault();
        setTempo(tempo - 0.1);
      } else if (e.key === "]") {
        e.preventDefault();
        setTempo(tempo + 0.1);
      } else if (e.code === "KeyM") {
        e.preventDefault();
        setMirror(!mirror);
      } else if (e.code === "KeyC") {
        e.preventDefault();
        setColChars(colChars >= 30 ? 18 : 36);
      } else if (e.code === "KeyB") {
        e.preventDefault();
        setAnchors(!anchors);
      } else if (e.code === "KeyV") {
        e.preventDefault();
        setMode("voice");
      } else if (e.code === "KeyA") {
        e.preventDefault();
        setMode("auto");
      } else if (e.code === "Escape") {
        e.preventDefault();
        onClose();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    handleNextLine,
    handlePrevLine,
    handleRestart,
    fontPx,
    setFontPx,
    tempo,
    setTempo,
    mirror,
    setMirror,
    colChars,
    setColChars,
    anchors,
    setAnchors,
    setMode,
    onClose,
  ]);

  // Vertical centering: keep active row at center, monotonic translateY inside replica
  useLayoutEffect(() => {
    if (!viewportRef.current || groups.length === 0) return;

    let targetGroupIdx = groups.findIndex((g) => g.includes(alignState.cursor));
    if (targetGroupIdx < 0) {
      targetGroupIdx =
        alignState.cursor >= words.length ? groups.length - 1 : 0;
    }

    const rowEl = rowRefs.current[targetGroupIdx];
    if (!rowEl) return;

    const viewportHeight = viewportRef.current.clientHeight;
    const rowOffset = rowEl.offsetTop;
    const rowHeight = rowEl.clientHeight;
    const rowCenter = rowOffset + rowHeight / 2;
    const targetY = viewportHeight / 2 - rowCenter;

    if (prevTranslateYRef.current === null) {
      prevTranslateYRef.current = targetY;
      setTranslateY(targetY);
    } else {
      // Invariant: внутри реплики сдвиг только вперёд (новое Y не больше прежнего)
      const nextY = Math.min(prevTranslateYRef.current, targetY);
      prevTranslateYRef.current = nextY;
      setTranslateY(nextY);
    }
  }, [alignState.cursor, groups, words.length, lineIndex]);

  return (
    <div className="fixed inset-0 z-50 flex flex-col bg-background text-text select-none">
      {/* Top Header */}
      <header className="flex items-center justify-between px-6 py-3 border-b border-surface-raised/40 bg-surface/20 backdrop-blur-md">
        <div className="flex items-center gap-3">
          <span className="px-2.5 py-1 rounded-lg bg-accent/20 border border-accent/30 text-accent font-bold text-sm tracking-wider">
            {currentLine.id}
          </span>
          <span className="text-sm font-semibold text-secondary">
            {lineIndex + 1} / {lines.length}
          </span>
          <span className="text-xs uppercase px-2 py-0.5 rounded bg-ground/60 border border-surface-raised font-mono text-secondary">
            {t(
              `settings.prompter.mode${mode.charAt(0).toUpperCase() + mode.slice(1)}`,
            )}
          </span>
          {isPaused ? (
            <span className="text-xs font-bold text-accent bg-accent/10 px-2 py-0.5 rounded border border-accent/20">
              {t("settings.prompter.paused")}
            </span>
          ) : (
            <span className="text-xs font-bold text-ok bg-ok/10 px-2 py-0.5 rounded border border-ok/20">
              {t("settings.prompter.playing")}
            </span>
          )}
        </div>

        {/* STT Status & Errors */}
        <div className="flex items-center gap-3 text-xs">
          {mode === "voice" && (
            <div className="flex items-center gap-1.5">
              <Mic
                className={`w-4 h-4 ${
                  sttError
                    ? "text-err"
                    : sttStatus === "listening"
                      ? "text-accent animate-pulse"
                      : "text-secondary"
                }`}
              />
              {sttError ? (
                <span className="text-err font-medium truncate max-w-xs">
                  {sttError}
                </span>
              ) : (
                <span className="text-secondary font-medium">
                  {sttStatus === "listening"
                    ? t("settings.prompter.listening")
                    : t("settings.prompter.waitingModel")}
                </span>
              )}
            </div>
          )}
        </div>

        {/* Clock & Close */}
        <div className="flex items-center gap-4">
          <div className="flex items-center gap-1.5 text-secondary font-mono text-xs">
            <Clock className="w-3.5 h-3.5" />
            <span>{clockStr}</span>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg bg-ground/60 hover:bg-surface border border-surface-raised text-secondary hover:text-white transition-colors"
            title={t("settings.prompter.exit")}
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      </header>

      {/* Main Viewport for Teleprompter Column */}
      <main
        ref={viewportRef}
        className={`relative flex-1 overflow-hidden flex flex-col items-center justify-start ${
          mirror ? "scale-x-[-1]" : ""
        }`}
      >
        {/* Countdown overlay for auto lead phase */}
        {leadCount !== null && (
          <div className="absolute inset-0 z-20 flex items-center justify-center pointer-events-none">
            <span className="text-8xl sm:text-9xl font-black text-accent drop-shadow-[0_0_24px_var(--color-accent-glow)] animate-ping">
              {leadCount}
            </span>
          </div>
        )}

        {/* Column of fixation groups */}
        <div
          ref={rowsContainerRef}
          style={{
            maxWidth: `${colChars}ch`,
            fontSize: `${fontPx}px`,
            transform: `translateY(${translateY}px)`,
          }}
          className="w-full flex flex-col items-center transition-transform duration-300 ease-out py-12"
        >
          {groups.map((groupIndices, gIdx) => {
            const isGroupActive = groupIndices.includes(alignState.cursor);
            return (
              <div
                key={gIdx}
                ref={(el) => {
                  rowRefs.current[gIdx] = el;
                }}
                className={`w-full flex flex-wrap justify-center items-baseline gap-x-3 py-1.5 leading-snug transition-opacity duration-200 ${
                  isGroupActive ? "opacity-100" : "opacity-80"
                }`}
              >
                {groupIndices.map((wordIdx) => {
                  const word = words[wordIdx];
                  const isPassed = wordIdx < alignState.cursor;
                  const isCurrent = wordIdx === alignState.cursor;
                  const isMatched = alignState.matched[wordIdx];

                  let wordNode: React.ReactNode = word;
                  if (anchors) {
                    const [head, tail] = wordAnchor(word);
                    wordNode = (
                      <>
                        <b className="font-extrabold">{head}</b>
                        <span>{tail}</span>
                      </>
                    );
                  }

                  let colorClasses = "text-secondary opacity-50";
                  if (isMatched) {
                    colorClasses =
                      "text-accent font-bold drop-shadow-[0_0_8px_var(--color-accent-glow)]";
                  } else if (isCurrent) {
                    colorClasses =
                      "text-white font-black underline decoration-accent decoration-4 underline-offset-4";
                  } else if (isPassed) {
                    colorClasses = "text-secondary opacity-40";
                  }

                  return (
                    <span
                      key={wordIdx}
                      className={`inline-block transition-all duration-150 ${colorClasses}`}
                    >
                      {wordNode}
                    </span>
                  );
                })}
              </div>
            );
          })}
        </div>
      </main>

      {/* Bottom Transport Bar */}
      <footer className="border-t border-surface-raised/40 bg-surface/30 backdrop-blur-md px-6 py-3 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-2">
          {/* Previous line */}
          <button
            onClick={handlePrevLine}
            disabled={lineIndex === 0}
            className="p-2.5 rounded-xl bg-ground/60 hover:bg-surface border border-surface-raised text-secondary hover:text-white disabled:opacity-30 disabled:pointer-events-none transition-colors"
            title={t("settings.prompter.prev")}
          >
            <SkipBack className="w-4 h-4" />
          </button>

          {/* Start / Pause */}
          <button
            onClick={() => setIsPaused((p) => !p)}
            className="px-5 py-2.5 rounded-xl bg-accent text-ground font-bold hover:bg-accent/90 transition-transform active:scale-95 flex items-center gap-2 text-sm shadow-lg shadow-accent/20"
            title={
              isPaused
                ? t("settings.prompter.play")
                : t("settings.prompter.pause")
            }
          >
            {isPaused ? (
              <Play className="w-4 h-4 fill-current" />
            ) : (
              <Pause className="w-4 h-4 fill-current" />
            )}
            <span>
              {isPaused
                ? t("settings.prompter.play")
                : t("settings.prompter.pause")}
            </span>
          </button>

          {/* Next line */}
          <button
            onClick={handleNextLine}
            disabled={lineIndex === lines.length - 1}
            className="p-2.5 rounded-xl bg-ground/60 hover:bg-surface border border-surface-raised text-secondary hover:text-white disabled:opacity-30 disabled:pointer-events-none transition-colors"
            title={t("settings.prompter.next")}
          >
            <SkipForward className="w-4 h-4" />
          </button>

          {/* Restart */}
          <button
            onClick={handleRestart}
            className="p-2.5 rounded-xl bg-ground/60 hover:bg-surface border border-surface-raised text-secondary hover:text-white transition-colors ml-2"
            title={t("settings.prompter.restart")}
          >
            <RotateCcw className="w-4 h-4" />
          </button>
        </div>

        {/* Quick adjustments: tempo and font */}
        <div className="flex items-center gap-4 text-xs text-secondary">
          <div className="flex items-center gap-2">
            <Gauge className="w-4 h-4" />
            <button
              onClick={() => setTempo(tempo - 0.1)}
              className="p-1 rounded bg-ground/60 border border-surface-raised hover:text-white"
              title={t("settings.prompter.slower")}
            >
              <Minus className="w-3 h-3" />
            </button>
            <span className="font-mono w-10 text-center font-bold text-white">
              {t("settings.prompter.unitTempo", { value: tempo.toFixed(1) })}
            </span>
            <button
              onClick={() => setTempo(tempo + 0.1)}
              className="p-1 rounded bg-ground/60 border border-surface-raised hover:text-white"
              title={t("settings.prompter.faster")}
            >
              <Plus className="w-3 h-3" />
            </button>
          </div>

          <div className="flex items-center gap-2">
            <Volume2 className="w-4 h-4" />
            <button
              onClick={() => setFontPx(fontPx - 4)}
              className="p-1 rounded bg-ground/60 border border-surface-raised hover:text-white"
              title={t("settings.prompter.fontSize")}
            >
              <Minus className="w-3 h-3" />
            </button>
            <span className="font-mono w-10 text-center font-bold text-white">
              {t("settings.prompter.unitPx", { value: fontPx })}
            </span>
            <button
              onClick={() => setFontPx(fontPx + 4)}
              className="p-1 rounded bg-ground/60 border border-surface-raised hover:text-white"
              title={t("settings.prompter.fontSize")}
            >
              <Plus className="w-3 h-3" />
            </button>
          </div>
        </div>

        {/* Hotkey hint */}
        <div className="hidden lg:block text-[11px] text-secondary/60 max-w-sm truncate text-right">
          {t("settings.prompter.hotkeyHint")}
        </div>
      </footer>
    </div>
  );
};
