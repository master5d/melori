import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { DataLocationDialog } from "@/consult/storage/DataLocationDialog";

export function DataLocationSettings() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<Awaited<
    ReturnType<typeof commands.storageStatus>
  > | null>(null);
  const [open, setOpen] = useState(false);
  const refresh = () => void commands.storageStatus().then(setStatus);
  useEffect(refresh, []);
  const overridden = status?.status === "ok" && status.data.overridden_by_env;
  return (
    <section className="space-y-3">
      <h2 className="font-display text-xl text-primary">
        {t("settings.melori.storage.title")}
      </h2>
      <p className="break-all font-mono text-xs text-secondary">
        {status?.status === "ok"
          ? status.data.path
          : t("settings.melori.storage.checking")}
      </p>
      {overridden ? (
        <p className="text-sm text-secondary">
          {t("settings.melori.storage.envOverride")}
        </p>
      ) : (
        <button
          type="button"
          onClick={() => setOpen(true)}
          className="bg-accent px-4 py-2 text-sm text-on-accent"
        >
          {t("settings.melori.storage.change")}
        </button>
      )}
      {open && status?.status === "ok" && (
        <DataLocationDialog
          current={status.data.path}
          onDone={() => {
            setOpen(false);
            refresh();
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </section>
  );
}
