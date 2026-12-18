import { useState } from "react";
import { ArrowRight, Radio, CircleHelp } from "lucide-react";
import { useRead, type Snapshot } from "./api";
import type { Brief, OwnerAction, TeamStatus } from "./generated";
import type { Open, Page } from "./navigation";
import { Alert, Avatar, Badge, Card, Empty } from "./ui";
import { useStamp, useText } from "./i18n";
import { useExpanded, useRecord } from "./workspace";
import { decisions, DecisionRow } from "./Brief";
import { Pagination } from "./Pagination";
import "./LiveTeam.css";

type Props = {
  workspace: string;
  s: Snapshot;
  open: Open;
  go: (page: Page, id?: string, receipt?: string) => void;
  live?: Brief;
  liveError?: unknown;
  compact?: boolean;
  focus?: string;
};

export function actionName(a: OwnerAction) {
  switch (a.kind) {
    case "delegate":
      return "Delegate reviewed work";
    case "receipt":
      return "Check receipt";
    case "transmission":
      return "Inspect transmission";
    default:
      return "Review handoff";
  }
}

export function OwnerRow({
  a,
  workspace,
  s,
  open,
  go,
}: Pick<Props, "workspace" | "s" | "open" | "go"> & { a: OwnerAction }) {
  const t = useText();
  const [inspect, select] = useState("");
  const detail = useRecord(
    workspace,
    s.window?.token,
    inspect ? { kind: "run", record: { id: inspect } } : undefined,
  );
  const run = (s.window ? detail.data : s)?.runs.find((r) => r.id === inspect);
  return (
    <div key={a.kind + a.id}>
      <button
        className="row"
        onClick={() => {
          if (a.kind === "transmission") select(a.id);
          else if (a.kind === "handoff") go("Handoffs", a.id);
          else if (a.kind === "receipt") go("Objectives", a.objective, a.id);
          else go("Objectives", a.objective);
        }}
      >
        <CircleHelp />
        <span className="grow">
          {a.subject}
          <small>
            {[t(actionName(a)), a.agent, a.kind === "receipt" ? a.id : ""]
              .filter(Boolean)
              .join(" · ")}
          </small>
        </span>
        <ArrowRight />
      </button>
      {inspect === a.id && (
        <>
          <Alert error={detail.error} />
          {run ? (
            <button onClick={() => open({ kind: "run", record: run })}>
              {t("Inspect transmission")} · {run.id}
            </button>
          ) : (
            <p>{t(detail.isFetching ? "Loading…" : "No results")}</p>
          )}
        </>
      )}
    </div>
  );
}

export function OwnerQueue({
  live,
  liveError,
  compact,
  go,
  focus,
  workspace,
  s,
  open,
}: Props) {
  const t = useText();
  const rows = live?.actions?.filter((a) => !focus || a.agent === focus) ?? [];
  if (!rows.length) return compact ? null : <Alert error={liveError} />;
  const render = (a: OwnerAction) => (
    <OwnerRow key={a.kind + a.id} {...{ a, workspace, s, open, go }} />
  );
  return (
    <Card title="Needs you" open={compact ? () => go("Inbox") : undefined}>
      <Alert error={liveError} />
      {compact ? (
        rows.slice(0, 4).map(render)
      ) : (
        <Pagination total={rows.length} label={t("Needs you")}>
          {(start, end) => rows.slice(start, end).map(render)}
        </Pagination>
      )}
    </Card>
  );
}

export function LiveTeam(props: Props) {
  const { s, live, liveError, compact, focus, go } = props;
  const t = useText();
  const [search, filter] = useState("");
  const [state, pick] = useState("");
  if (focus) return <Home {...props} id={focus} />;
  if (!live?.team)
    return compact ? null : (
      <>
        <Alert error={liveError} />
        {!liveError && <p role="status">{t("Loading…")}</p>}
      </>
    );
  const people = new Map(s.agents.map((a) => [a.id, a]));
  const titles = new Map(s.tasks.map((task) => [task.id, task.title]));
  const counts = new Map<string, number>();
  const needs = new Map<string, number>();
  for (const a of live.actions ?? [])
    if (a.agent) needs.set(a.agent, (needs.get(a.agent) ?? 0) + 1);
  for (const r of s.runs)
    if (r.status === "manual" || r.decision === "pending")
      needs.set(r.agent, (needs.get(r.agent) ?? 0) + 1);
  const all = [...live.team].sort(
    (a, b) =>
      Number(!a.run) - Number(!b.run) ||
      (needs.get(b.agent) ?? 0) - (needs.get(a.agent) ?? 0) ||
      b.remaining - a.remaining,
  );
  for (const row of all)
    counts.set(row.state, (counts.get(row.state) ?? 0) + 1);
  const rows = all.filter(
    (r) =>
      (!state || state === r.state) &&
      [
        people.get(r.agent)?.name,
        r.agent,
        r.task,
        titles.get(r.task),
        r.blockers.join(" "),
      ]
        .join(" ")
        .toLowerCase()
        .includes(search.toLowerCase()),
  );
  const render = (r: TeamStatus) => (
    <button
      key={r.agent}
      className="row team-row"
      data-state={r.state}
      onClick={() => go("Live team", r.agent)}
    >
      <Avatar id={r.agent} />
      <span className="grow">
        {people.get(r.agent)?.name || r.agent}
        <small>
          {[
            needs.has(r.agent)
              ? t("Needs you") + " · " + needs.get(r.agent)
              : "",
            titles.get(r.task) || r.task,
            r.blockers.length
              ? t("Dependencies") + " · " + r.blockers.join(", ")
              : "",
            r.remaining ? t("Open tasks") + " · " + r.remaining : "",
          ]
            .filter(Boolean)
            .join(" / ") || people.get(r.agent)?.role}
        </small>
      </span>
      <Badge>{r.state}</Badge>
      <ArrowRight />
    </button>
  );
  return (
    <Card title="Live team" open={compact ? () => go("Live team") : undefined}>
      {!compact && (
        <>
          <Alert error={liveError} />
          <div className="actions">
            <input
              type="search"
              aria-label={t("Filter")}
              placeholder={t("Filter")}
              value={search}
              onChange={(e) => filter(e.target.value)}
            />
            <button aria-pressed={!state} onClick={() => pick("")}>
              {t("All statuses")} · {all.length}
            </button>
            {[...new Set([...counts.keys(), ...(state ? [state] : [])])].map(
              (key) => (
                <button
                  key={key}
                  aria-pressed={key === state}
                  onClick={() => pick(key)}
                >
                  {t(key)} · {counts.get(key) ?? 0}
                </button>
              ),
            )}
          </div>
        </>
      )}
      {s.paused && <Badge>paused</Badge>}
      {!compact && <ObjectiveWatch workspace={props.workspace} go={go} />}
      {!rows.length ? (
        <Empty />
      ) : compact ? (
        rows.slice(0, 5).map(render)
      ) : (
        <Pagination
          key={JSON.stringify([state, search])}
          label={t("Live team")}
          total={rows.length}
        >
          {(start, end) => rows.slice(start, end).map(render)}
        </Pagination>
      )}
    </Card>
  );
}

function ObjectiveWatch({ workspace, go }: Pick<Props, "workspace" | "go">) {
  const t = useText();
  const board = useRead(workspace, ["objectives", {}], 5000);
  const goals =
    board.data?.objectives.filter((g) => g.status === "active") ?? [];
  if (!goals.length) return <Alert error={board.error} />;
  return (
    <section className="team-targets" aria-label={t("Objectives")}>
      <Alert error={board.error} />
      {goals.map((goal) => (
        <button key={goal.id} onClick={() => go("Objectives", goal.id)}>
          <strong>{goal.title}</strong>
          <span>
            {goal.progress ?? t("Unknown")} / {goal.target} {goal.metric}
          </span>
          <small>
            {goal.lead} · {t("Run limit")} {goal.used} / {goal.limit}
          </small>
          {goal.autonomy
            ?.filter(
              (a) =>
                a.enabled &&
                a.reason &&
                ["idle", "blocked", "standby"].includes(a.state),
            )
            .map((a) => (
              <small key={a.agent}>
                {a.agent} · {t(a.state)} · {a.reason}
              </small>
            ))}
        </button>
      ))}
    </section>
  );
}

function Home(props: Props & { id: string }) {
  const { s, workspace, id, go, open, live, liveError } = props;
  const t = useText(),
    stamp = useStamp();
  const expanded = useExpanded(workspace, s.window?.token, true);
  const board = useRead(workspace, ["objectives", {}], 5000);
  const data = s.window ? expanded.data : s;
  const person = data?.agents.find((a) => a.id === id);
  const status = live?.team?.find((a) => a.agent === id);
  const back = (
    <button onClick={() => go("Live team")}>{t("Live team")}</button>
  );
  if (!data || !person)
    return (
      <>
        {back}
        <Alert error={expanded.error} />
        <p>{t(expanded.isFetching ? "Loading…" : "No results")}</p>
      </>
    );
  const runs = data.runs.filter((r) => r.agent === id).reverse();
  const tasks = data.tasks.filter(
    (task) => task.owner === id && task.status !== "done",
  );
  const schedules = data.schedules.filter((a) => a.agent === id);
  const notes = data.notes.filter(
    (a) => a.scope === id && a.scope !== "private" && a.scope !== "shared",
  );
  const goals =
    board.data?.objectives.filter(
      (g) =>
        g.lead === id ||
        g.eligible?.includes(id) ||
        g.steps.some((step) => step.assigned === id) ||
        g.autonomy?.some((a) => a.agent === id) ||
        g.messages?.some((m) => m.from === id || m.to === id),
    ) ?? [];
  const reviews = decisions({
    ...data,
    runs,
    board: { ...data.board, posts: [], flows: [] },
  });
  return (
    <div className="agent-home">
      <div className="actions">
        {back}
        <button
          onClick={() =>
            open({
              kind: "agent",
              record: person,
              human: person.kind === "human",
            })
          }
        >
          {t("Edit")}
        </button>
      </div>
      <Alert error={expanded.error || liveError} />
      <section className="card">
        <header>
          <h2>
            <Avatar id={id} />
            {person.name}
          </h2>
          <Badge>{person.status}</Badge>
        </header>
        <p>
          {[
            id,
            person.role,
            person.department,
            person.runtime,
            ...(person.skills ?? [person.skill]),
          ]
            .filter(Boolean)
            .join(" · ")}
        </p>
        {person.goal && <p>{person.goal}</p>}
        {status && (
          <div className="actions">
            <Radio />
            <strong>{t(status.state)}</strong>
            {[status.task, ...status.blockers].join(" · ")}
          </div>
        )}
      </section>
      <OwnerQueue {...props} focus={id} liveError={undefined} />
      {!!reviews.length && (
        <Card title="Needs review">
          {reviews.map((item) => (
            <DecisionRow key={item.id} item={item} open={open} />
          ))}
        </Card>
      )}
      <div className="columns">
        <div>
          <Card title="Open tasks">
            {tasks.length ? (
              tasks.map((task) => (
                <button
                  key={task.id}
                  className="row"
                  onClick={() => open({ kind: "work", record: task })}
                >
                  <span>
                    {task.title}
                    <small>
                      {[
                        task.id,
                        task.due,
                        task.dependencies &&
                          t("Dependencies") + " · " + task.dependencies,
                      ]
                        .filter(Boolean)
                        .join(" / ")}
                    </small>
                  </span>
                </button>
              ))
            ) : (
              <Empty />
            )}
          </Card>
          <Card title="Agent conversation">
            <Alert error={board.error} />
            {board.isPending ? (
              <p>{t("Loading…")}</p>
            ) : goals.length ? (
              goals.map((g) => {
                const enrollment = g.autonomy?.find((a) => a.agent === id);
                return (
                  <section key={g.id} className="team-goal">
                    <button
                      className="row"
                      onClick={() => go("Objectives", g.id)}
                    >
                      <span className="grow">
                        {g.title}
                        <small>
                          {g.progress ?? "—"} / {g.target} {g.metric} ·{" "}
                          {t("Run limit")} {g.used} / {g.limit}
                        </small>
                      </span>
                      <ArrowRight />
                    </button>
                    {enrollment && (
                      <p>
                        {t(enrollment.state)} · {enrollment.reason}
                      </p>
                    )}
                    {g.messages
                      ?.filter(
                        (m) =>
                          m.from === id ||
                          m.to === id ||
                          (m.to === "team" && g.eligible?.includes(id)),
                      )
                      .slice(-4)
                      .map((m) => (
                        <p key={m.id}>
                          <small>
                            {m.from} → {m.to} · {stamp(m.at)}
                          </small>
                          {m.text}
                        </p>
                      ))}
                  </section>
                );
              })
            ) : (
              <Empty />
            )}
          </Card>
        </div>
        <div>
          <Card title="Recent runs">
            {runs.length ? (
              <Pagination total={runs.length} label={t("Recent runs")}>
                {(start, end) =>
                  runs.slice(start, end).map((r) => (
                    <button
                      className="row"
                      key={r.id}
                      onClick={() => open({ kind: "run", record: r })}
                    >
                      <span className="grow">
                        {r.task}
                        <small>{stamp(r.created)}</small>
                      </span>
                      <Badge>{r.status}</Badge>
                    </button>
                  ))
                }
              </Pagination>
            ) : (
              <Empty />
            )}
          </Card>
          <Card title="Schedules">
            {schedules.length ? (
              schedules.map((record) => (
                <button
                  className="row"
                  key={record.id}
                  onClick={() => open({ kind: "schedule", record })}
                >
                  <span>
                    {record.task}
                    <small>
                      {record.rule} · {record.time} {record.zone}
                    </small>
                  </span>
                  <Badge>{record.enabled ? "enabled" : "disabled"}</Badge>
                </button>
              ))
            ) : (
              <Empty />
            )}
          </Card>
          <Card title="Memory">
            {notes.length ? (
              notes.map((record) => (
                <button
                  className="row"
                  key={record.id}
                  onClick={() => open({ kind: "note", record })}
                >
                  <span>
                    {record.id}
                    <small>{record.text.slice(0, 160)}</small>
                  </span>
                  <Badge>{record.status}</Badge>
                </button>
              ))
            ) : (
              <Empty />
            )}
          </Card>
        </div>
      </div>
    </div>
  );
}
