import React, { useState, useRef, useMemo } from "react";
import { useTranslation } from "react-i18next";
import {
  ScrollText,
  Upload,
  Play,
  Settings2,
  Sliders,
  Type,
  Columns,
  Sparkles,
  Timer,
  PauseCircle,
  Gauge,
  FlipHorizontal,
  Check,
  AlertCircle,
} from "lucide-react";
import { usePrompterStore, type PrompterMode } from "@/stores/prompterStore";
import { parseScript, type PrompterLine } from "./script";
import { PrompterStage } from "./PrompterStage";

export const PrompterSettings: React.FC = () => {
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
    script,
    setFontPx,
    setColChars,
    setMaxWords,
    setAnchors,
    setLeadSec,
    setGapSec,
    setTempo,
    setMirror,
    setMode,
    setScript,
  } = usePrompterStore();

  const [isStageOpen, setIsStageOpen] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const { lines, parseError } = useMemo(() => {
    if (!script.trim()) {
      return { lines: [] as PrompterLine[], parseError: null };
    }
    try {
      const parsed = parseScript(script);
      return { lines: parsed, parseError: null };
    } catch (err) {
      return {
        lines: [] as PrompterLine[],
        parseError: err instanceof Error ? err.message : String(err),
      };
    }
  }, [script]);

  const handleFileUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = (event) => {
      const text = event.target?.result;
      if (typeof text === "string") {
        setScript(text);
      }
    };
    reader.readAsText(file);
    e.target.value = "";
  };

  const modes: { id: PrompterMode; labelKey: string }[] = [
    { id: "voice", labelKey: "settings.prompter.modeVoice" },
    { id: "auto", labelKey: "settings.prompter.modeAuto" },
    { id: "manual", labelKey: "settings.prompter.modeManual" },
  ];

  return (
    <div className="w-full max-w-4xl mx-auto flex flex-col gap-6 animate-in fade-in duration-500 pb-12">
      {/* Stage modal overlay */}
      {isStageOpen && lines.length > 0 && (
        <PrompterStage lines={lines} onClose={() => setIsStageOpen(false)} />
      )}

      {/* Main Panel */}
      <div className="relative overflow-hidden rounded-3xl border border-surface-raised bg-surface/30 backdrop-blur-2xl p-6 sm:p-8 flex flex-col gap-6 shadow-2xl">
        {/* Glow Spheres in the Background */}
        <div className="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 w-80 h-80 rounded-full bg-accent/10 blur-[100px] pointer-events-none" />
        <div className="absolute top-10 right-10 w-40 h-40 rounded-full bg-accent/5 blur-[80px] pointer-events-none" />

        {/* Header */}
        <div className="w-full flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4 z-10">
          <div className="flex items-center gap-3">
            <div className="p-2.5 rounded-2xl bg-accent/10 border border-accent/20 text-accent">
              <ScrollText className="w-5 h-5" />
            </div>
            <div>
              <h2 className="text-xl font-black text-white tracking-tight leading-none">
                {t("settings.prompter.title")}
              </h2>
              <span className="text-[10px] text-secondary font-bold uppercase tracking-wider">
                {t("settings.prompter.subtitle")}
              </span>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <input
              type="file"
              ref={fileInputRef}
              onChange={handleFileUpload}
              accept=".md,.markdown,.json"
              className="hidden"
            />
            <button
              onClick={() => fileInputRef.current?.click()}
              className="px-3 py-2 rounded-xl bg-ground/60 hover:bg-surface border border-surface-raised text-secondary hover:text-accent transition-colors flex items-center gap-1.5 text-xs font-semibold"
              title={t("settings.prompter.uploadFile")}
            >
              <Upload className="w-3.5 h-3.5" />
              <span>{t("settings.prompter.uploadFile")}</span>
            </button>
            <button
              onClick={() => setIsStageOpen(true)}
              disabled={lines.length === 0}
              className="px-4 py-2 rounded-xl bg-accent text-ground font-bold hover:bg-accent/90 disabled:opacity-40 disabled:pointer-events-none transition-all flex items-center gap-2 text-xs shadow-md shadow-accent/20"
            >
              <Play className="w-3.5 h-3.5 fill-current" />
              <span>{t("settings.prompter.openStage")}</span>
            </button>
          </div>
        </div>

        {/* Script Editor Card */}
        <div className="flex flex-col gap-3 z-10">
          <div className="flex items-center justify-between">
            <label className="text-xs font-bold text-secondary uppercase tracking-wider">
              {t("settings.prompter.scriptLabel")}
            </label>
            {lines.length > 0 && (
              <span className="text-xs font-semibold text-accent bg-accent/10 border border-accent/20 px-2.5 py-0.5 rounded-lg flex items-center gap-1">
                <Check className="w-3 h-3" />
                {t("settings.prompter.linesCount", { count: lines.length })}
              </span>
            )}
          </div>

          <textarea
            value={script}
            onChange={(e) => setScript(e.target.value)}
            placeholder={t("settings.prompter.scriptPlaceholder")}
            rows={8}
            className="w-full bg-ground/60 border border-surface-raised focus:border-accent rounded-2xl p-4 text-xs font-mono text-white placeholder:text-secondary/60 focus:outline-none transition-colors resize-y"
          />

          {parseError ? (
            <div className="flex items-center gap-2 p-3 rounded-xl bg-err/10 border border-err/20 text-err text-xs font-medium">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span>
                {t("settings.prompter.parseError", { error: parseError })}
              </span>
            </div>
          ) : !script.trim() ? (
            <p className="text-xs text-secondary/70">
              {t("settings.prompter.emptyHint")}
            </p>
          ) : null}
        </div>

        {/* Settings Group */}
        <div className="flex flex-col gap-4 border-t border-surface-raised/40 pt-6 z-10">
          <div className="flex items-center gap-2">
            <Sliders className="w-4 h-4 text-accent" />
            <h3 className="text-sm font-bold text-white tracking-wide">
              {t("settings.prompter.settingsTitle")}
            </h3>
          </div>

          {/* Mode Selector */}
          <div className="flex flex-col gap-1.5">
            <span className="text-xs font-semibold text-secondary">
              {t("settings.prompter.mode")}
            </span>
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
              {modes.map((m) => (
                <button
                  key={m.id}
                  onClick={() => setMode(m.id)}
                  className={`px-3 py-2.5 rounded-xl border text-xs font-bold transition-all text-center ${
                    mode === m.id
                      ? "bg-accent/20 border-accent text-accent shadow-sm"
                      : "bg-ground/60 border-surface-raised text-secondary hover:text-white hover:bg-surface/40"
                  }`}
                >
                  {t(m.labelKey)}
                </button>
              ))}
            </div>
          </div>

          {/* Grid of Sliders and Toggles */}
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4 mt-2">
            {/* Font size */}
            <div className="p-4 rounded-2xl bg-ground/40 border border-surface-raised/60 flex flex-col gap-2">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-white flex items-center gap-1.5">
                  <Type className="w-3.5 h-3.5 text-secondary" />
                  {t("settings.prompter.fontSize")}
                </span>
                <span className="font-mono text-accent font-bold">
                  {t("settings.prompter.unitPx", { value: fontPx })}
                </span>
              </div>
              <input
                type="range"
                min={24}
                max={160}
                value={fontPx}
                onChange={(e) => setFontPx(Number(e.target.value))}
                className="w-full accent-accent cursor-pointer"
              />
            </div>

            {/* Column chars */}
            <div className="p-4 rounded-2xl bg-ground/40 border border-surface-raised/60 flex flex-col gap-2">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-white flex items-center gap-1.5">
                  <Columns className="w-3.5 h-3.5 text-secondary" />
                  {t("settings.prompter.columnWidth")}
                </span>
                <span className="font-mono text-accent font-bold">
                  {t("settings.prompter.unitCh", { value: colChars })}
                </span>
              </div>
              <input
                type="range"
                min={10}
                max={40}
                value={colChars}
                onChange={(e) => setColChars(Number(e.target.value))}
                className="w-full accent-accent cursor-pointer"
              />
            </div>

            {/* Max words per group */}
            <div className="p-4 rounded-2xl bg-ground/40 border border-surface-raised/60 flex flex-col gap-2">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-white flex items-center gap-1.5">
                  <Settings2 className="w-3.5 h-3.5 text-secondary" />
                  {t("settings.prompter.maxWords")}
                </span>
                <span className="font-mono text-accent font-bold">
                  {maxWords}
                </span>
              </div>
              <input
                type="range"
                min={2}
                max={4}
                value={maxWords}
                onChange={(e) => setMaxWords(Number(e.target.value))}
                className="w-full accent-accent cursor-pointer"
              />
            </div>

            {/* Tempo */}
            <div className="p-4 rounded-2xl bg-ground/40 border border-surface-raised/60 flex flex-col gap-2">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-white flex items-center gap-1.5">
                  <Gauge className="w-3.5 h-3.5 text-secondary" />
                  {t("settings.prompter.tempo")}
                </span>
                <span className="font-mono text-accent font-bold">
                  {t("settings.prompter.unitTempo", {
                    value: tempo.toFixed(1),
                  })}
                </span>
              </div>
              <input
                type="range"
                min={0.4}
                max={3.0}
                step={0.1}
                value={tempo}
                onChange={(e) => setTempo(Number(e.target.value))}
                className="w-full accent-accent cursor-pointer"
              />
            </div>

            {/* Lead time */}
            <div className="p-4 rounded-2xl bg-ground/40 border border-surface-raised/60 flex flex-col gap-2">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-white flex items-center gap-1.5">
                  <Timer className="w-3.5 h-3.5 text-secondary" />
                  {t("settings.prompter.leadTime")}
                </span>
                <span className="font-mono text-accent font-bold">
                  {t("settings.prompter.unitSec", { value: leadSec })}
                </span>
              </div>
              <input
                type="range"
                min={0}
                max={5}
                step={0.5}
                value={leadSec}
                onChange={(e) => setLeadSec(Number(e.target.value))}
                className="w-full accent-accent cursor-pointer"
              />
            </div>

            {/* Gap time */}
            <div className="p-4 rounded-2xl bg-ground/40 border border-surface-raised/60 flex flex-col gap-2">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-white flex items-center gap-1.5">
                  <PauseCircle className="w-3.5 h-3.5 text-secondary" />
                  {t("settings.prompter.gapTime")}
                </span>
                <span className="font-mono text-accent font-bold">
                  {t("settings.prompter.unitSec", { value: gapSec })}
                </span>
              </div>
              <input
                type="range"
                min={0}
                max={5}
                step={0.5}
                value={gapSec}
                onChange={(e) => setGapSec(Number(e.target.value))}
                className="w-full accent-accent cursor-pointer"
              />
            </div>
          </div>

          {/* Boolean Toggles */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 mt-2">
            <button
              onClick={() => setAnchors(!anchors)}
              className={`p-4 rounded-2xl border flex items-center justify-between transition-all ${
                anchors
                  ? "bg-accent/10 border-accent/30 text-white"
                  : "bg-ground/40 border-surface-raised/60 text-secondary"
              }`}
            >
              <div className="flex items-center gap-2 text-xs font-semibold">
                <Sparkles className="w-4 h-4 text-accent" />
                <span>{t("settings.prompter.anchors")}</span>
              </div>
              <div
                className={`w-5 h-5 rounded-md flex items-center justify-center border transition-colors ${
                  anchors
                    ? "bg-accent border-accent text-ground"
                    : "border-surface-raised"
                }`}
              >
                {anchors && <Check className="w-3.5 h-3.5" />}
              </div>
            </button>

            <button
              onClick={() => setMirror(!mirror)}
              className={`p-4 rounded-2xl border flex items-center justify-between transition-all ${
                mirror
                  ? "bg-accent/10 border-accent/30 text-white"
                  : "bg-ground/40 border-surface-raised/60 text-secondary"
              }`}
            >
              <div className="flex items-center gap-2 text-xs font-semibold">
                <FlipHorizontal className="w-4 h-4 text-accent" />
                <span>{t("settings.prompter.mirror")}</span>
              </div>
              <div
                className={`w-5 h-5 rounded-md flex items-center justify-center border transition-colors ${
                  mirror
                    ? "bg-accent border-accent text-ground"
                    : "border-surface-raised"
                }`}
              >
                {mirror && <Check className="w-3.5 h-3.5" />}
              </div>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
