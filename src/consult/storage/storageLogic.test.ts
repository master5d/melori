import { describe, expect, it } from "vitest";
import {
  errorLabel,
  formatBytes,
  probeView,
  progressLabel,
  resultLabel,
} from "./storageLogic";

const t = ((key: string, values?: Record<string, unknown>) =>
  `${key}:${JSON.stringify(values ?? {})}`) as never;
const probe = (extra = {}) => ({
  encryption: "on",
  writable: true,
  free_bytes: 10_000,
  melori_clients: null,
  cloud: null,
  ...extra,
});

describe("storageLogic", () => {
  it("requires separate cloud acknowledgement", () => {
    const view = probeView(probe({ cloud: "onedrive" }), t, {
      unencrypted: true,
      cloud: false,
    });
    expect(view.needsCloudAck).toBe(true);
    expect(view.canSave).toBe(false);
    expect(view.cloudLabel).toContain("onedrive");
  });
  it("requires acknowledgement for an unencrypted or unknown disk", () => {
    expect(
      probeView(probe({ encryption: "off" }), t, {
        unencrypted: false,
        cloud: true,
      }).canSave,
    ).toBe(false);
    expect(
      probeView(probe({ encryption: "unknown" }), t, {
        unencrypted: false,
        cloud: true,
      }).needsAck,
    ).toBe(true);
    expect(
      probeView(probe(), t, { unencrypted: false, cloud: true }).needsAck,
    ).toBe(false);
  });
  it("exposes existing clients and writable guard", () => {
    expect(
      probeView(probe({ melori_clients: 2 }), t, {
        unencrypted: true,
        cloud: true,
      }).existingClients,
    ).toBe(2);
    expect(
      probeView(probe({ writable: false }), t, {
        unencrypted: true,
        cloud: true,
      }).canSave,
    ).toBe(false);
  });
  it("formats progress and bytes", () => {
    expect(progressLabel({ stage: "copy", done: 2, total: 5 }, t)).toContain(
      "2",
    );
    expect(progressLabel({ stage: "failed", done: 0, total: 0 }, t)).toContain(
      "failed",
    );
    expect(formatBytes(1024 ** 3)).toContain("GB");
    expect(formatBytes(1024 ** 2)).toContain("MB");
  });
  it("turns shell error codes into readable text", () => {
    expect(errorLabel("refused:meeting_active", t)).toContain(
      "errors.meeting_active",
    );
    const rolled = errorLabel("rolled_back:verify_mismatch", t);
    expect(rolled).toContain("errors.verify_mismatch");
    expect(rolled).toContain("errors.rolledBack");
    expect(errorLabel("refused:something_new", t)).toContain("errors.generic");
    expect(errorLabel("engine unavailable", t)).toContain("errors.generic");
  });
  it("describes the move result", () => {
    expect(
      resultLabel({ moved_files: 3, old_in_trash: true, old_left_at: null }, t),
    ).toContain("result.movedTrash");
    expect(
      resultLabel(
        { moved_files: 3, old_in_trash: false, old_left_at: "C:/old" },
        t,
      ),
    ).toContain("C:/old");
    expect(
      resultLabel(
        { moved_files: 0, old_in_trash: false, old_left_at: "C:/old" },
        t,
      ),
    ).toContain("result.useExisting");
  });
});
