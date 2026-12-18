import { reviewGates } from "./gates";
import { AlertCircle, ArrowRight, Clock3 } from "lucide-react";
import type { Snapshot } from "./api";
import type { Open, Panel } from "./navigation";
import { useStamp, useText } from "./i18n";
import { combine, Pagination, rows } from "./Pagination";

export type Decision = {
  panel: Panel;
  subject: string;
  kind: string;
  expires: number;
  id: string;
};

// All of these links lead to full evidence. Authorization stays in the engine.
export function decisions(s: Snapshot): Decision[] {
  const items: Decision[] = [];
  for (const r of s.runs) {
    if (r.decision === "pending" || r.status === "manual") {
      items.push({
        id: "run/" + r.id,
        panel: { kind: "run", record: r },
        expires: r.expires,
        subject: r.task + " · " + r.agent,
        kind:
          r.status === "manual"
            ? r.runtime === "codex"
              ? "Review Codex request"
              : "Submit result"
            : "Review",
      });
    }
  }
  for (const p of s.board.posts) {
    if (p.status === "pending")
      items.push({
        id: "post/" + p.id,
        panel: { kind: "post", record: p },
        subject: p.title + " · " + p.destination,
        kind: "Outbox",
        expires: p.expires,
      });
  }
  for (const f of s.board.flows) {
    const [gate] = reviewGates(f);
    if (gate)
      items.push({
        id: "flow/" + f.id,
        panel: { kind: "flow", record: f },
        subject: f.name + " · " + gate.title,
        kind: "Human review",
        expires: 0,
      });
  }
  const now = Date.now() / 1000;
  const rank = (d: Decision) =>
    !d.expires
      ? Infinity
      : d.expires <= now
        ? Number.MAX_SAFE_INTEGER
        : d.expires;
  return items.sort((a, b) => rank(a) - rank(b));
}

export function DecisionRow({ item, open }: { item: Decision; open: Open }) {
  const stamp = useStamp();
  const t = useText();
  return (
    <button className="row" onClick={() => open(item.panel)}>
      <Clock3 />
      <span className="grow">
        {item.subject}
        <small>
          {t(item.kind)}
          {item.expires > 0 &&
            " · " +
              t(item.expires * 1000 <= Date.now() ? "Expired" : "Expires") +
              " " +
              stamp(item.expires)}
        </small>
      </span>
      <ArrowRight />
    </button>
  );
}

export function Brief({
  s,
  open,
  items,
  extra,
}: {
  extra?: number;
  s: Snapshot;
  open: Open;
  items: Decision[];
}) {
  const stamp = useStamp();
  const t = useText();
  const done = new Set(
    s.tasks.filter((a) => a.status === "done").map((a) => a.id),
  );
  const blockedIds = new Set(s.window?.blocked);
  const failedIds = new Set(s.window?.failures);
  const blocked = s.tasks.filter(
    (a) =>
      a.status !== "done" &&
      (s.window
        ? blockedIds.has(a.id)
        : a.dependencies
            .split(",")
            .some((id) => id.trim() && !done.has(id.trim()))),
  );
  const last = new Map(s.runs.map((r) => [r.task, r]));
  const failures = Array.from(last.values()).filter((r) =>
    s.window ? failedIds.has(r.id) : r.status === "failed" && !done.has(r.task),
  );
  const missed = s.events.find(
    (e) => e.action === "missed" || e.action === "blocked",
  );
  const message = s.messages.find((m) => !m.ack);
  const recent = s.events.filter(
    (e) => e.at * 1000 > Date.now() - 86400000,
  ).length;
  const issues = combine([
    rows(blocked, (a) => (
      <button
        className="row"
        key={"task/" + a.id}
        onClick={() => open({ kind: "work", record: a })}
      >
        <span>
          {a.id} · {a.owner || t("Unassigned")}
          <small>
            {t("Dependencies")} · {a.dependencies}
          </small>
        </span>
      </button>
    )),
    rows(failures, (r) => (
      <button
        className="row"
        key={"run/" + r.id}
        onClick={() => open({ kind: "run", record: r })}
      >
        {r.task} · {r.agent} · {stamp(r.created)}
      </button>
    )),
  ]);
  return (
    <>
      <p>
        {t("Recent changes")} (24 h) · {recent}
        {recent >= 250 ? "+" : ""} &nbsp; / &nbsp; {t("Enabled schedules")} ·{" "}
        {s.schedules.filter((s) => s.enabled).length}
      </p>
      {items[0] ? (
        <DecisionRow item={items[0]} open={open} />
      ) : extra ? (
        <p>
          {t("Needs you")} · {extra}
        </p>
      ) : message ? (
        <p>
          {t("Hand off")} · {message.task} → {message.agent}
        </p>
      ) : (
        <p>{t("No pending decisions")}</p>
      )}
      {!!(blocked.length || failures.length || missed) && (
        <details>
          <summary>
            <AlertCircle /> {t("Blocked work")} · {blocked.length} &nbsp; /
            &nbsp; {t("Failed runs")} · {failures.length}
            {missed && " / " + t("Schedule alert")}
          </summary>
          <Pagination
            label={t("Blocked work") + " · " + t("Failed runs")}
            total={issues.total}
          >
            {issues.render}
          </Pagination>
          {missed && (
            <button
              className="row"
              onClick={() => open({ kind: "event", record: missed })}
            >
              {t(missed.action)} · {stamp(missed.at)}
            </button>
          )}
        </details>
      )}
    </>
  );
}
