import { useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { consultApi, type ImportPreview as ApiImportPreview } from "../api";
import {
  importSummary,
  isDuplicateImport,
  mediaSegments,
  pickMediaDate,
  previewRow,
  toBase64,
} from "./importLogic";

interface Props {
  clientId: string;
  onClose: () => void;
  onImported: () => void;
}

interface ImportItem {
  file?: File;
  name: string;
  mediaPath?: string;
  durationMs?: number;
  preview: ApiImportPreview | null;
  date: string;
  me: string | undefined;
  error: string | null;
}

export function ImportDialog({ clientId, onClose, onImported }: Props) {
  const { t } = useTranslation();
  const [step, setStep] = useState<"files" | "preview" | "done">("files");
  const [items, setItems] = useState<ImportItem[]>([]);
  const [busy, setBusy] = useState(false);
  const [results, setResults] = useState<
    { imported?: boolean; duplicate?: boolean }[]
  >([]);
  const [progress, setProgress] = useState<string | null>(null);
  const cancelMedia = useRef(false);

  const previewFile = async (
    file: File,
    me?: string,
  ): Promise<ApiImportPreview> => {
    const preview = await consultApi.importPreview(clientId, {
      filename: file.name,
      content_base64: toBase64(await file.arrayBuffer()),
      file_mtime_ms: file.lastModified,
      ...(me ? { me } : {}),
    });
    return preview;
  };

  const chooseFiles = async (files: FileList | null) => {
    if (!files?.length) return;
    setBusy(true);
    const next: ImportItem[] = [];
    for (const file of [...files]) {
      try {
        const preview = await previewFile(file);
        next.push({
          file,
          name: file.name,
          preview,
          date: preview.date,
          me: undefined,
          error: null,
        });
      } catch (cause) {
        next.push({
          file,
          name: file.name,
          preview: null,
          date: "",
          me: undefined,
          error:
            cause instanceof Error
              ? cause.message
              : t("consult.errors.request"),
        });
      }
    }
    setItems(next);
    setStep("preview");
    setBusy(false);
  };

  const chooseMedia = async () => {
    const selected = await open({
      multiple: true,
      filters: [
        {
          name: t("consult.memory.import.recordingsFilter"),
          extensions: ["mp4", "webm", "m4a", "flac", "mp3", "wav"],
        },
      ],
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    setBusy(true);
    cancelMedia.current = false;
    const next: ImportItem[] = [];
    for (let index = 0; index < paths.length; index += 1) {
      if (cancelMedia.current) break;
      const path = paths[index];
      setProgress(
        t("consult.memory.import.transcribingProgress", {
          current: index + 1,
          total: paths.length,
        }),
      );
      const name = path.split(/[\\/]/).pop() ?? path;
      try {
        const sha = await commands.fileSha256(path);
        if (sha.status !== "ok") throw new Error(sha.error);
        const transcript = await commands.transcribeFileToString(
          path,
          null,
          null,
          false,
          null,
          "json",
          null,
        );
        if (transcript.status !== "ok") throw new Error(transcript.error);
        const segments = mediaSegments(transcript.data);
        if (!segments.length) {
          throw new Error(t("consult.memory.import.emptyTranscript"));
        }
        const created = await commands.mediaCreatedAt(path);
        const mtime = await commands.fileMtimeMs(path);
        if (mtime.status !== "ok") throw new Error(mtime.error);
        const picked = pickMediaDate(name, created, mtime.data);
        if (!picked) throw new Error(t("consult.memory.import.noDate"));
        const date = picked.date;
        next.push({
          name,
          mediaPath: path,
          date,
          me: undefined,
          error: null,
          durationMs: Math.max(0, ...segments.map((segment) => segment.end_ms)),
          preview: {
            sha256: sha.data,
            duplicate: false,
            date,
            date_source: picked.source,
            needs_check: picked.needsCheck,
            speakers: {},
            lines: [],
            kind: "media",
            segments,
          },
        });
      } catch (cause) {
        next.push({
          name,
          date: "",
          me: undefined,
          preview: null,
          error:
            cause instanceof Error
              ? cause.message
              : t("consult.errors.request"),
        });
      }
    }
    setItems((current) => [...current, ...next]);
    setStep("preview");
    setProgress(null);
    setBusy(false);
  };

  const setMe = async (index: number, me: string) => {
    const item = items[index];
    if (!item.preview || item.preview.duplicate || !item.file) return;
    setBusy(true);
    try {
      const preview = await previewFile(item.file, me || undefined);
      setItems((current) =>
        current.map((entry, i) =>
          i === index
            ? // re-preview only changes who is "me"; a date the practitioner already corrected stays
              { ...entry, preview, me: me || undefined }
            : entry,
        ),
      );
    } catch (cause) {
      setItems((current) =>
        current.map((entry, i) =>
          i === index
            ? {
                ...entry,
                error:
                  cause instanceof Error
                    ? cause.message
                    : t("consult.errors.request"),
              }
            : entry,
        ),
      );
    } finally {
      setBusy(false);
    }
  };

  const importItems = async () => {
    setBusy(true);
    const nextResults: { imported?: boolean; duplicate?: boolean }[] = [];
    for (const item of items) {
      if (!item.preview || item.preview.duplicate || item.error) {
        nextResults.push({ duplicate: item.preview?.duplicate });
        continue;
      }
      try {
        await consultApi.importSession(clientId, {
          filename: item.name,
          sha256: item.preview.sha256,
          date: item.date,
          kind: item.preview.kind,
          segments: item.preview.segments,
          source_meta: {
            date_source: item.preview.date_source,
            duration_ms: item.durationMs ?? 0,
          },
        });
        nextResults.push({ imported: true });
      } catch (cause) {
        nextResults.push({
          imported: false,
          duplicate: cause instanceof Error && isDuplicateImport(cause.message),
        });
        setItems((current) =>
          current.map((entry) =>
            entry === item
              ? {
                  ...entry,
                  error:
                    cause instanceof Error
                      ? cause.message
                      : t("consult.errors.request"),
                }
              : entry,
          ),
        );
      }
    }
    setResults(nextResults);
    setStep("done");
    setBusy(false);
    onImported();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-6"
      role="dialog"
      aria-modal="true"
    >
      <section className="max-h-[90vh] w-full max-w-5xl overflow-auto border border-rule bg-surface p-6 text-primary shadow-xl">
        <header className="mb-6 flex items-center justify-between border-b border-rule pb-4">
          <div>
            <p className="font-mono text-xs text-secondary">
              {t(`consult.memory.import.steps.${step}`)}
            </p>
            <h2 className="font-serif text-3xl font-semibold">
              {t("consult.memory.import.title")}
            </h2>
          </div>
          <button
            type="button"
            className="text-secondary underline"
            onClick={onClose}
          >
            {t("common.close")}
          </button>
        </header>

        {step === "files" && (
          <div className="flex min-h-40 flex-col items-center justify-center gap-4 border border-dashed border-rule-strong text-accent">
            {progress ?? (busy ? t("consult.memory.import.reading") : null)}
            {progress && (
              <button
                type="button"
                className="underline"
                onClick={() => {
                  cancelMedia.current = true;
                }}
              >
                {t("consult.memory.import.cancel")}
              </button>
            )}
            <label className="cursor-pointer underline">
              {t("consult.memory.import.chooseFiles")}
              <input
                type="file"
                multiple
                accept=".docx,.md"
                className="sr-only"
                disabled={busy}
                onChange={(event) => void chooseFiles(event.target.files)}
              />
            </label>
            <button
              type="button"
              className="underline"
              disabled={busy}
              onClick={() => void chooseMedia()}
            >
              {t("consult.memory.import.chooseMedia")}
            </button>
          </div>
        )}

        {step === "preview" && (
          <>
            {items.some((item) => item.mediaPath) && (
              <p className="mb-4 text-sm text-secondary">
                {t("consult.memory.import.mediaSpeakerHint")}
              </p>
            )}
            <div className="overflow-x-auto">
              <table className="w-full border-collapse text-left text-sm">
                <thead>
                  <tr className="border-b border-rule text-secondary">
                    <th className="p-3">{t("consult.memory.import.file")}</th>
                    <th className="p-3">{t("consult.memory.import.date")}</th>
                    <th className="p-3">
                      {t("consult.memory.import.speakers")}
                    </th>
                    <th className="p-3">{t("consult.memory.import.status")}</th>
                  </tr>
                </thead>
                <tbody>
                  {items.map((item, index) => {
                    const row = item.preview && previewRow(item.preview, t);
                    return (
                      <tr
                        key={`${item.name}-${index}`}
                        className={`border-b border-rule ${row?.disabled ? "opacity-50" : ""}`}
                      >
                        <td className="p-3 align-top">{item.name}</td>
                        <td className="p-3 align-top">
                          {row ? (
                            <>
                              <input
                                type="date"
                                value={item.date}
                                disabled={row.disabled}
                                onChange={(event) =>
                                  setItems((current) =>
                                    current.map((entry, i) =>
                                      i === index
                                        ? { ...entry, date: event.target.value }
                                        : entry,
                                    ),
                                  )
                                }
                                className="h-9 border-b border-rule-strong bg-transparent font-mono text-sm"
                              />
                              <small className="block text-secondary">
                                {row.sourceLabel}
                              </small>
                              {row.needsCheck && (
                                <small className="block text-warning">
                                  {t("consult.memory.import.checkDate")}
                                </small>
                              )}
                            </>
                          ) : (
                            "—"
                          )}
                        </td>
                        <td className="p-3 align-top">
                          {row?.speakers.map((speaker) => (
                            <label
                              key={speaker.name}
                              className="mb-1 flex items-center gap-2"
                            >
                              <input
                                type="radio"
                                name={`me-${index}`}
                                checked={item.me === speaker.name}
                                disabled={row.disabled || busy}
                                onChange={() => void setMe(index, speaker.name)}
                              />
                              <span>
                                {speaker.name} ({speaker.count})
                              </span>
                            </label>
                          ))}
                        </td>
                        <td className="p-3 align-top">
                          {row?.disabled &&
                            t("consult.memory.import.duplicate")}
                          {item.error && (
                            <span className="text-err">{item.error}</span>
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
            <footer className="mt-6 flex justify-end gap-3">
              <button
                type="button"
                className="h-11 border border-rule-strong px-5"
                onClick={() => setStep("files")}
              >
                {t("consult.memory.import.chooseMore")}
              </button>
              <button
                type="button"
                disabled={
                  busy ||
                  items.every(
                    (item) =>
                      !item.preview || item.preview.duplicate || !!item.error,
                  )
                }
                className="h-11 bg-accent px-5 font-semibold text-on-accent disabled:opacity-50"
                onClick={() => void importItems()}
              >
                {t("consult.memory.import.import", {
                  count: items.filter(
                    (item) =>
                      item.preview && !item.preview.duplicate && !item.error,
                  ).length,
                })}
              </button>
            </footer>
          </>
        )}

        {step === "done" && (
          <div>
            <p className="font-serif text-xl">{importSummary(results, t)}</p>
            <button
              type="button"
              className="mt-6 h-11 bg-accent px-5 font-semibold text-on-accent"
              onClick={onClose}
            >
              {t("common.close")}
            </button>
          </div>
        )}
      </section>
    </div>
  );
}
