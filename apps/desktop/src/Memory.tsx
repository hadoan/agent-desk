import { useState } from "react";
import { Pin, PinOff } from "lucide-react";
import { call, stamp, type Save, type Snapshot } from "./api";
import { Submit } from "./Editor";
import { type Note } from "./generated";
import { useText } from "./i18n";
import { Alert, Field } from "./ui";

type Props = {
  record?: Note;
  workspace: string;
  s: Snapshot;
  save: Save;
};

type Summary = {
  digest: string;
  scope: string;
  source: string;
  text: string;
};

function ScopeTools({
  workspace,
  scope,
  save,
}: Pick<Props, "workspace" | "save"> & { scope: string }) {
  const t = useText();
  const [preview, show] = useState<Summary>();
  const [error, fail] = useState<unknown>();
  const [busy, wait] = useState(false);
  const target = scope === "private" || scope === "shared" ? t(scope) : scope;
  async function summarize() {
    wait(true);
    show(undefined);
    fail(undefined);
    try {
      show(await call<Summary>(workspace, "note-summary", { scope }));
    } catch (error) {
      fail(error);
    } finally {
      wait(false);
    }
  }
  return (
    <>
      <details>
        <summary>
          {t("Summary proposal")} · {target}
        </summary>
        <p>
          {t(
            "Review excerpts from up to eight active notes. No provider receives them.",
          )}
        </p>
        <button disabled={busy} onClick={summarize}>
          {t(busy ? "Loading…" : "Preview summary")}
        </button>
        <Alert error={error} />
        {preview && (
          <>
            <pre>{preview.text}</pre>
            <p>{preview.source}</p>
            <Submit
              save={save}
              command={(pick) => [
                "note-propose",
                { scope, digest: preview.digest, ...pick("id") },
              ]}
              label="Save proposal"
            >
              <Field name="id" label="New note ID" required />
            </Submit>
          </>
        )}
      </details>
      <details>
        <summary>
          {t("Export scope")} · {target}
        </summary>
        <p>
          {t(
            "The file contains all current notes in this scope, including archived notes. Store it privately.",
          )}
        </p>
        <Submit
          save={save}
          command={(pick) => [
            "memory-file",
            { scope, confirm: workspace, ...pick("format") },
          ]}
          label="Export"
          confirm
        >
          <Field
            label="Format"
            name="format"
            options={["markdown", "json"]}
            value="markdown"
            required
          />
        </Submit>
      </details>
    </>
  );
}

export function MemoryEditor({ record: n, workspace, s, save }: Props) {
  const t = useText();
  // Keep the version visible when editing began. A background refresh must
  // never upgrade the version attached to stale, unsaved input.
  const [version] = useState(() =>
    String(n ? (s.note_versions?.[n.id] ?? 0) : 0),
  );
  const rule = n ? s.retention?.[n.id] : undefined;
  const roles = s.agents
    .filter((a) => a.kind === "agent" && a.status === "active")
    .map((a) => a.id);
  return (
    <>
      {n && (
        <div className="actions">
          <small>
            {n.id} · v{version}
          </small>
          <button
            onClick={() =>
              save("note-pin", { id: n.id, version, pinned: String(!n.pinned) })
            }
          >
            {n.pinned ? <PinOff /> : <Pin />}
            {t(n.pinned ? "Unpin" : "Pin")}
          </button>
          <button onClick={() => save("note-history", { id: n.id })}>
            {t("History")}
          </button>
        </div>
      )}
      <p>
        {t(
          "Keep credentials and customer records out of notes. Only active role and shared notes can enter a run.",
        )}
      </p>
      <Submit
        command={(pick) => [
          "note",
          {
            version,
            ...pick(
              "id",
              "scope",
              "source",
              "confidence",
              "status",
              "pinned",
              "text",
              "review_date",
              "retention_days",
            ),
          },
        ]}
        save={save}
      >
        <Field label="ID" name="id" required value={n?.id} locked={!!n} />
        <Field
          name="scope"
          label="Scope"
          value={n?.scope || "private"}
          options={[
            ...new Set([
              "private",
              "shared",
              ...roles,
              ...(n ? [n.scope] : []),
            ]),
          ]}
          required
        />
        <Field name="source" label="Source" value={n?.source} required />
        <Field
          name="confidence"
          label="Confidence"
          value={n?.confidence || "medium"}
        />
        <Field
          name="status"
          label="Status"
          value={n?.status || "active"}
          options={["active", "proposed", "archived"]}
          required
        />
        <Field
          name="pinned"
          label="Pinned"
          value={n?.pinned ?? false}
          options={["true", "false"]}
          required
        />
        <Field name="text" label="Note" kind="area" value={n?.text} required />
        <Field
          name="review_date"
          label="Archive for review (UTC)"
          kind="date"
          value={n ? s.review_dates?.[n.id] : ""}
        />
        <Field
          name="retention_days"
          label="Archive after days"
          kind="number"
          value={rule?.days}
          hint="From this save, 1–3650 days. Leave blank for no timer."
        />
        {rule && (
          <small className="wide">
            {t("Archive deadline")} · {stamp(rule.until)}
          </small>
        )}
      </Submit>
      {n && (
        <>
          <ScopeTools
            key={workspace + ":" + n.scope}
            {...{ workspace, save }}
            scope={n.scope}
          />
          <details>
            <summary>{t("Remove note")}</summary>
            <p>
              {t(
                "Removal clears this note and its history. A private backup is created. Existing runs, copies and exports remain.",
              )}
            </p>
            <Submit
              command={(pick) => [
                "note-remove",
                { id: n.id, version, ...pick("confirm") },
              ]}
              label="Remove note"
              save={save}
              confirm
            >
              <Field name="confirm" label="Type the note ID" required />
            </Submit>
          </details>
        </>
      )}
    </>
  );
}
