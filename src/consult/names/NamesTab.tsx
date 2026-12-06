import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { consultApi, type EngineClient, type NameEntry } from "../api";
import { groupNames, namesErrorMessage } from "./namesLogic";

export function NamesTab({ client }: { client: EngineClient }) {
  const { t } = useTranslation();
  const [entries, setEntries] = useState<NameEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [real, setReal] = useState("");
  const [kind, setKind] = useState<NameEntry["kind"]>("person");
  const load = () =>
    void consultApi
      .names(client.id)
      .then((result) => setEntries(result.entries))
      .catch((e) => setError(namesErrorMessage(e, t)));
  useEffect(load, [client.id]);
  const rescan = async () => {
    try {
      await consultApi.scanNames(client.id);
      load();
    } catch (cause) {
      setError(namesErrorMessage(cause, t));
    }
  };
  const save = (next: NameEntry[]) =>
    void consultApi
      .updateNames(client.id, next)
      .then((result) => setEntries(result.entries))
      .catch((e) => setError(namesErrorMessage(e, t)));
  const grouped = groupNames(entries);
  const add = () => {
    if (!real.trim()) return;
    const label =
      kind === "client"
        ? "⟦Клиент⟧"
        : `⟦${kind === "place" ? "Место" : kind === "org" ? "Организация" : "Человек"}-${entries.length + 1}⟧`;
    save([
      ...entries,
      {
        real: real.trim(),
        kind,
        label,
        forms: [real.trim()],
        status: "confirmed",
      },
    ]);
    setReal("");
  };
  return (
    <section
      className="space-y-4"
      aria-label={t("consult.names.title", "Names")}
    >
      <div className="flex items-center justify-between">
        <h2 className="font-display text-xl text-primary">
          {t("consult.names.title", "Names")}
        </h2>
        <button
          type="button"
          className="text-accent underline"
          onClick={() => void rescan()}
        >
          {t("consult.names.rescan", "Search again")}
        </button>
      </div>
      {error && <p className="text-sm text-warn">{error}</p>}
      {(["candidate", "confirmed", "ignored"] as const).map((status) => (
        <div key={status} className="space-y-2">
          <h3 className="text-sm font-semibold text-secondary">
            {t(`consult.names.status.${status}`, status)}
          </h3>
          {grouped[status].map((entry) => (
            <div
              key={entry.label}
              className="flex items-center justify-between border-b border-rule py-2 text-sm"
            >
              <span>
                <strong>{entry.real}</strong>{" "}
                <span className="text-secondary">
                  {entry.label} · {entry.forms.join(", ")}
                </span>
              </span>
              <span className="flex gap-3">
                <button
                  type="button"
                  className="text-accent underline"
                  onClick={() =>
                    save(
                      entries.map((item) =>
                        item === entry
                          ? { ...item, status: "confirmed" }
                          : item,
                      ),
                    )
                  }
                >
                  {t("consult.names.confirm", "Confirm")}
                </button>
                <button
                  type="button"
                  className="text-secondary underline"
                  onClick={() =>
                    save(
                      entries.map((item) =>
                        item === entry ? { ...item, status: "ignored" } : item,
                      ),
                    )
                  }
                >
                  {t("consult.names.ignore", "Not a name")}
                </button>
              </span>
            </div>
          ))}
        </div>
      ))}
      <div className="flex flex-wrap gap-2 border-t border-rule pt-3">
        <input
          className="border-b border-rule-strong bg-transparent px-1 py-2 text-primary"
          value={real}
          onChange={(e) => setReal(e.target.value)}
          placeholder={t("consult.names.name", "Name")}
        />
        <select
          className="border-b border-rule-strong bg-transparent text-primary"
          value={kind}
          onChange={(e) => setKind(e.target.value as NameEntry["kind"])}
        >
          <option value="person">
            {t("consult.names.kind.person", "Person")}
          </option>
          <option value="place">
            {t("consult.names.kind.place", "Place")}
          </option>
          <option value="org">
            {t("consult.names.kind.org", "Organization")}
          </option>
        </select>
        <button
          type="button"
          className="bg-accent px-3 py-2 text-sm text-on-accent"
          onClick={add}
        >
          {t("consult.names.add", "Add")}
        </button>
      </div>
    </section>
  );
}
