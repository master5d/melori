import type { TFunction } from "i18next";
import type { StorageMoveEvent, StorageProbe } from "@/bindings";

export function formatBytes(bytes: number, locale = "en-US"): string {
  const unit = bytes >= 1024 ** 3 ? "GB" : bytes >= 1024 ** 2 ? "MB" : "KB";
  const divisor = unit === "GB" ? 1024 ** 3 : unit === "MB" ? 1024 ** 2 : 1024;
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(bytes / divisor)} ${unit}`;
}

export function probeView(
  probe: StorageProbe,
  t: TFunction,
  acks: { unencrypted: boolean; cloud: boolean },
) {
  const needsAck = probe.encryption === "off" || probe.encryption === "unknown";
  const needsCloudAck = probe.cloud !== null;
  const canSave =
    probe.writable &&
    (!needsAck || acks.unencrypted) &&
    (!needsCloudAck || acks.cloud);
  return {
    encryptionLabel: t(
      `settings.melori.storage.encryption.${probe.encryption}`,
    ),
    needsAck,
    needsCloudAck,
    cloudLabel: probe.cloud
      ? t(`settings.melori.storage.cloud.${probe.cloud}`)
      : null,
    canSave,
    existingClients:
      probe.melori_clients && probe.melori_clients > 0
        ? probe.melori_clients
        : 0,
  };
}

/** Reasons the shell reports as `refused:<kind>` / `rolled_back:<kind>`; others fall back to generic. */
const KNOWN_ERRORS = new Set([
  "meeting_active",
  "probe_failed",
  "not_writable",
  "unencrypted_not_acknowledged",
  "cloud_not_acknowledged",
  "no_existing_data",
  "current_unreadable",
  "new_unreadable",
  "same_folder",
  "new_inside_old",
  "old_inside_new",
  "not_enough_space",
  "not_empty",
  "engine_unavailable",
  "engine_did_not_stop",
  "engine_did_not_start",
  "verify_mismatch",
  "copy_failed",
  "finalize_failed",
  "setting_not_saved",
  "client_count_mismatch",
  "env_override",
]);

export function errorLabel(error: string, t: TFunction): string {
  const [stage, kind = ""] = error.split(":", 2);
  const known = KNOWN_ERRORS.has(kind);
  const text = known
    ? t(`settings.melori.storage.errors.${kind}`)
    : t("settings.melori.storage.errors.generic");
  return stage === "rolled_back"
    ? `${text} ${t("settings.melori.storage.errors.rolledBack")}`
    : text;
}

export function resultLabel(
  result: {
    moved_files: number;
    old_in_trash: boolean;
    old_left_at: string | null;
  },
  t: TFunction,
): string {
  if (result.moved_files === 0 && result.old_left_at)
    return t("settings.melori.storage.result.useExisting", {
      path: result.old_left_at,
    });
  if (result.old_in_trash)
    return t("settings.melori.storage.result.movedTrash", {
      count: result.moved_files,
    });
  return t("settings.melori.storage.result.movedLeft", {
    count: result.moved_files,
    path: result.old_left_at ?? "",
  });
}

export function progressLabel(event: StorageMoveEvent, t: TFunction): string {
  if (event.stage === "copy")
    return t("settings.melori.storage.progress.copy", {
      done: event.done,
      total: event.total,
    });
  if (event.stage === "failed")
    return t("settings.melori.storage.progress.failed");
  if (event.stage === "done") return t("settings.melori.storage.progress.done");
  return t(`settings.melori.storage.progress.${event.stage}`);
}
