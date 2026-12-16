import { useState } from "react";
import { useRead, type Save } from "./api";
import type { EventRow } from "./generated";
import { Submit } from "./Editor";
import { useText } from "./i18n";
import { Alert, Empty, Field } from "./ui";
import type { ReactNode } from "react";

type Settings = {
  days: number;
  entries: number;
  cleared_through: string;
  version: string;
};
type Row = EventRow & { version: string };
type Props = {
  workspace: string;
  save: Save;
  matches: (value: Row) => boolean;
  event: (row: Row, index: number) => ReactNode;
};

export function ActivityHistory({ workspace, save, matches, event }: Props) {
  const t = useText();
  const [stack, setStack] = useState<string[]>([]);
  const before = stack.at(-1);
  const history = useRead<Row[]>(
    workspace,
    ["history", before ? { before } : {}],
    20000,
  );
  const settings = useRead<Settings>(
    workspace,
    ["activity-settings", {}],
    20000,
  );
  const rows = history.data ?? [];
  const visible = rows.filter(matches);
  const policy = settings.data;
  return (
    <>
      <details>
        <summary>{t("History settings")}</summary>
        <Alert error={settings.error} />
        {policy && (
          <div key={policy.version}>
            <p>
              {t(
                "These limits apply to visible history. The audit trail, runs, decisions and receipts remain.",
              )}
            </p>
            <Submit
              save={save}
              command={(pick) => [
                "activity-config",
                {
                  confirm: workspace,
                  version: policy.version,
                  ...pick("days", "entries"),
                },
              ]}
              confirm
            >
              <Field
                label="Days to show"
                kind="number"
                name="days"
                value={policy.days}
                required
                hint="1–3650"
              />
              <Field
                label="Maximum entries"
                kind="number"
                name="entries"
                value={policy.entries}
                required
                hint="1–5000"
              />
            </Submit>
            <p>
              {t(
                "The export contains actor IDs, actions and timestamps. Keep it private.",
              )}
            </p>
            <Submit
              save={save}
              command={() => [
                "activity-export",
                { confirm: workspace, version: policy.version },
              ]}
              label="Export history"
              confirm
            />
            <details>
              <summary>{t("Clear visible history")}</summary>
              <p>
                {t(
                  "The clear event remains visible. Recover earlier events within the current limits at any time.",
                )}
              </p>
              <Submit
                save={save}
                command={(pick) => [
                  "activity-clear",
                  { version: policy.version, ...pick("confirm") },
                ]}
                label="Clear visible history"
                confirm
              >
                <Field label="Workspace ID" name="confirm" required />
              </Submit>
            </details>
            {policy.cleared_through !== "0" && (
              <Submit
                save={save}
                command={() => [
                  "activity-recover",
                  { confirm: workspace, version: policy.version },
                ]}
                label="Recover history"
                confirm
              />
            )}
          </div>
        )}
      </details>
      <Alert error={history.error} />
      <div className="surface">
        {visible.length ? (
          visible.map(event)
        ) : (
          <Empty label={history.isPending ? "Loading…" : "No results"} />
        )}
      </div>
      <div className="actions">
        <button disabled={!before} onClick={() => setStack([])}>
          {t("Latest")}
        </button>
        <button disabled={!before} onClick={() => setStack(stack.slice(0, -1))}>
          {t("Newer")}
        </button>
        <button
          disabled={rows.length !== 100 || history.isFetching}
          onClick={() => setStack([...stack, rows[rows.length - 1].version])}
        >
          {t("Older")}
        </button>
        <small>{t("Filters apply to this page.")}</small>
      </div>
    </>
  );
}
