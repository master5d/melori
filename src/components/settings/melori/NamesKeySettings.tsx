import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";

type Mode = "idle" | "export" | "import";

/** The key that encrypts every client's name map: state, and moving it to another computer. */
export function NamesKeySettings() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<{
    ok: boolean;
    weak_store: boolean;
  } | null>(null);
  const [mode, setMode] = useState<Mode>("idle");
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [ackImport, setAckImport] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(
    null,
  );

  const refresh = () => void commands.namesKeyStatus().then(setStatus);
  useEffect(refresh, []);

  const reset = () => {
    setMode("idle");
    setPassword("");
    setRepeat("");
    setAckImport(false);
  };

  const exportKey = async () => {
    const path = await save({
      defaultPath: "melori-names-key.mkey",
      filters: [{ name: "melori key", extensions: ["mkey"] }],
    });
    if (!path) return;
    setBusy(true);
    const result = await commands.namesKeyExport(password, path);
    setBusy(false);
    setMessage(
      result.status === "ok"
        ? { ok: true, text: t("consult.namesKey.exported") }
        : { ok: false, text: t("consult.namesKey.exportFailed") },
    );
    if (result.status === "ok") reset();
  };

  const importKey = async () => {
    const path = await open({
      multiple: false,
      filters: [{ name: "melori key", extensions: ["mkey"] }],
    });
    if (typeof path !== "string") return;
    setBusy(true);
    const result = await commands.namesKeyImport(password, path);
    setBusy(false);
    setMessage(
      result.status === "ok"
        ? { ok: true, text: t("consult.namesKey.imported") }
        : { ok: false, text: t("consult.namesKey.importFailed") },
    );
    if (result.status === "ok") {
      reset();
      refresh();
    }
  };

  const passwordOk = password.length >= 8;
  const canExport = passwordOk && password === repeat && !busy;
  const canImport = password.length > 0 && ackImport && !busy;

  return (
    <section className="space-y-3">
      <h2 className="font-display text-xl text-primary">
        {t("consult.namesKey.title")}
      </h2>
      <p className="text-sm text-secondary">{t("consult.namesKey.explain")}</p>
      <p className={`text-sm ${status?.ok ? "text-secondary" : "text-err"}`}>
        {status === null
          ? t("consult.namesKey.checking")
          : status.ok
            ? t("consult.namesKey.ready")
            : t("consult.namesKey.missing")}
      </p>
      {status?.weak_store && (
        <p className="text-sm text-warn">{t("consult.namesKey.weak")}</p>
      )}

      {mode === "idle" && (
        <div className="flex gap-3">
          <button
            type="button"
            disabled={!status?.ok}
            className="border border-rule-strong px-3 py-2 text-sm text-primary disabled:opacity-50"
            onClick={() => {
              setMessage(null);
              setMode("export");
            }}
          >
            {t("consult.namesKey.export")}
          </button>
          <button
            type="button"
            className="border border-rule-strong px-3 py-2 text-sm text-primary"
            onClick={() => {
              setMessage(null);
              setMode("import");
            }}
          >
            {t("consult.namesKey.import")}
          </button>
        </div>
      )}

      {mode !== "idle" && (
        <div className="space-y-3 border border-rule p-4">
          <p className="text-sm text-secondary">
            {mode === "export"
              ? t("consult.namesKey.exportExplain")
              : t("consult.namesKey.importExplain")}
          </p>
          <input
            type="password"
            autoComplete="new-password"
            className="w-full border-b border-rule-strong bg-transparent py-2 text-primary"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder={t("consult.namesKey.password")}
          />
          {mode === "export" && (
            <>
              <input
                type="password"
                autoComplete="new-password"
                className="w-full border-b border-rule-strong bg-transparent py-2 text-primary"
                value={repeat}
                onChange={(e) => setRepeat(e.target.value)}
                placeholder={t("consult.namesKey.repeat")}
              />
              {password.length > 0 && !passwordOk && (
                <p className="text-xs text-secondary">
                  {t("consult.namesKey.tooShort")}
                </p>
              )}
              {repeat.length > 0 && password !== repeat && (
                <p className="text-xs text-err">
                  {t("consult.namesKey.mismatch")}
                </p>
              )}
            </>
          )}
          {mode === "import" && (
            <label className="flex gap-2 text-sm text-warn">
              <input
                type="checkbox"
                checked={ackImport}
                onChange={(e) => setAckImport(e.target.checked)}
              />
              {t("consult.namesKey.warning")}
            </label>
          )}
          <div className="flex gap-3">
            <button
              type="button"
              disabled={mode === "export" ? !canExport : !canImport}
              className="bg-accent px-3 py-2 text-sm text-on-accent disabled:opacity-50"
              onClick={() =>
                void (mode === "export" ? exportKey() : importKey())
              }
            >
              {mode === "export"
                ? t("consult.namesKey.exportChoose")
                : t("consult.namesKey.importChoose")}
            </button>
            <button
              type="button"
              disabled={busy}
              className="px-3 py-2 text-sm text-secondary underline"
              onClick={reset}
            >
              {t("consult.namesKey.cancel")}
            </button>
          </div>
        </div>
      )}

      {message && (
        <p
          role={message.ok ? "status" : "alert"}
          className={`text-sm ${message.ok ? "text-secondary" : "text-err"}`}
        >
          {message.text}
        </p>
      )}
    </section>
  );
}
