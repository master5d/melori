import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { useTranslation } from "react-i18next";
import {
  commands,
  events,
  type StorageMoveResult,
  type StorageProbe,
} from "@/bindings";
import {
  errorLabel,
  formatBytes,
  probeView,
  progressLabel,
  resultLabel,
} from "./storageLogic";

interface Props {
  /** The folder the engine uses now. */
  current: string;
  /** First run: "keep it here" is offered and the window can be postponed. */
  firstRun?: boolean;
  onDone: () => void;
  onClose: () => void;
}

/** Choose where client data lives: keep the current folder, move to another, or use the
 *  melori data already in another folder (spec 2026-10-01 § 2–3). */
export function DataLocationDialog({
  current,
  firstRun,
  onDone,
  onClose,
}: Props) {
  const { t, i18n } = useTranslation();
  const [target, setTarget] = useState<string | null>(
    firstRun ? current : null,
  );
  const [probe, setProbe] = useState<StorageProbe | null>(null);
  const [ackUnencrypted, setAckUnencrypted] = useState(false);
  const [ackCloud, setAckCloud] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<string | null>(null);
  const [result, setResult] = useState<string | null>(null);
  const keepingCurrent = target === current;

  useEffect(() => {
    let off: (() => void) | undefined;
    void events.storageMoveEvent
      .listen((e) => setProgress(progressLabel(e.payload, t)))
      .then((f) => {
        off = f;
      });
    return () => off?.();
  }, [t]);

  useEffect(() => {
    if (!target) return;
    let live = true;
    setProbe(null);
    setError(null);
    setAckUnencrypted(false);
    setAckCloud(false);
    void commands.storageProbe(target).then((r) => {
      if (!live) return;
      if (r.status === "ok") setProbe(r.data);
      else setError(errorLabel(r.error, t));
    });
    return () => {
      live = false;
    };
  }, [target, t]);

  const choose = async () => {
    const selected = await open({ directory: true });
    if (typeof selected === "string") setTarget(selected);
  };

  const finish = (r: StorageMoveResult | null) => {
    setBusy(false);
    setProgress(null);
    setResult(
      r ? resultLabel(r, t) : t("settings.melori.storage.result.confirmed"),
    );
  };

  const run = async (action: "keep" | "move" | "existing") => {
    if (!target) return;
    setBusy(true);
    setError(null);
    if (action === "keep") {
      const r = await commands.storageConfirm(ackUnencrypted, ackCloud);
      if (r.status === "ok") finish(null);
      else {
        setBusy(false);
        setError(errorLabel(r.error, t));
      }
      return;
    }
    const r = await commands.storageMove(
      target,
      ackUnencrypted,
      ackCloud,
      action === "existing",
    );
    if (r.status === "ok") finish(r.data);
    else {
      setBusy(false);
      setProgress(null);
      setError(errorLabel(r.error, t));
    }
  };

  const view = probe
    ? probeView(probe, t, { unencrypted: ackUnencrypted, cloud: ackCloud })
    : null;

  return (
    <div
      className="fixed inset-0 z-30 flex items-center justify-center bg-black/40 p-6"
      role="dialog"
      aria-modal="true"
    >
      <section className="w-full max-w-xl space-y-5 border border-rule bg-background p-7 shadow-xl">
        <h1 className="font-display text-2xl text-primary">
          {t("settings.melori.storage.title")}
        </h1>
        {result ? (
          <>
            <p role="status" className="text-sm text-primary">
              {result}
            </p>
            <button
              type="button"
              onClick={onDone}
              className="bg-accent px-4 py-2 text-sm text-on-accent"
            >
              {t("settings.melori.storage.close")}
            </button>
          </>
        ) : (
          <>
            <p className="text-sm text-secondary">
              {t("settings.melori.storage.description")}
            </p>
            {target && (
              <p className="break-all font-mono text-xs text-secondary">
                {keepingCurrent && (
                  <span className="mr-2 font-sans">
                    {t("settings.melori.storage.currentLabel")}
                  </span>
                )}
                {target}
              </p>
            )}
            {target && !probe && !error && (
              <p className="text-sm text-secondary">
                {t("settings.melori.storage.checking")}
              </p>
            )}
            {probe && view && (
              <div className="space-y-3 text-sm">
                <p>{view.encryptionLabel}</p>
                {probe.free_bytes > 0 && (
                  <p className="text-secondary">
                    {t("settings.melori.storage.free", {
                      size: formatBytes(probe.free_bytes, i18n.language),
                    })}
                  </p>
                )}
                {!probe.writable && (
                  <p className="text-err">
                    {t("settings.melori.storage.errors.not_writable")}
                  </p>
                )}
                {!keepingCurrent && view.existingClients > 0 && (
                  <p>
                    {t("settings.melori.storage.existing", {
                      count: view.existingClients,
                    })}
                  </p>
                )}
                {view.needsAck && (
                  <label className="flex gap-2">
                    <input
                      type="checkbox"
                      checked={ackUnencrypted}
                      onChange={(e) => setAckUnencrypted(e.target.checked)}
                    />
                    {t("settings.melori.storage.ackUnencrypted")}
                  </label>
                )}
                {view.needsCloudAck && (
                  <label className="flex gap-2">
                    <input
                      type="checkbox"
                      checked={ackCloud}
                      onChange={(e) => setAckCloud(e.target.checked)}
                    />
                    {t("settings.melori.storage.ackCloud", {
                      provider: view.cloudLabel,
                    })}
                  </label>
                )}
                <div className="flex flex-wrap gap-3">
                  {keepingCurrent ? (
                    <button
                      type="button"
                      disabled={!view.canSave || busy}
                      onClick={() => void run("keep")}
                      className="bg-accent px-4 py-2 text-on-accent disabled:opacity-50"
                    >
                      {t("settings.melori.storage.keepHere")}
                    </button>
                  ) : view.existingClients > 0 ? (
                    <button
                      type="button"
                      disabled={!view.canSave || busy}
                      onClick={() => void run("existing")}
                      className="bg-accent px-4 py-2 text-on-accent disabled:opacity-50"
                    >
                      {t("settings.melori.storage.useExisting")}
                    </button>
                  ) : (
                    <button
                      type="button"
                      disabled={!view.canSave || busy}
                      onClick={() => void run("move")}
                      className="bg-accent px-4 py-2 text-on-accent disabled:opacity-50"
                    >
                      {t("settings.melori.storage.moveHere")}
                    </button>
                  )}
                </div>
              </div>
            )}
            <div className="flex flex-wrap gap-3 text-sm">
              <button
                type="button"
                disabled={busy}
                onClick={() => void choose()}
                className="border border-edge-strong px-4 py-2 text-primary disabled:opacity-50"
              >
                {target && !keepingCurrent
                  ? t("settings.melori.storage.chooseOther")
                  : t("settings.melori.storage.choose")}
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={onClose}
                className="px-4 py-2 text-secondary underline disabled:opacity-50"
              >
                {firstRun
                  ? t("settings.melori.storage.later")
                  : t("settings.melori.storage.cancel")}
              </button>
            </div>
            {progress && (
              <p role="status" className="text-sm text-secondary">
                {progress}
              </p>
            )}
            {error && (
              <p role="alert" className="text-sm text-err">
                {error}
              </p>
            )}
          </>
        )}
      </section>
    </div>
  );
}
