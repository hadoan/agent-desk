import { useMemo, useState, type ReactNode } from "react";
import { useQueries } from "@tanstack/react-query";
import {
  ArrowUpRight,
  Bot,
  CheckCheck,
  ChevronRight,
  ClipboardList,
  Clock3,
  Columns3,
  Eye,
  History,
  Inbox,
  List,
  Network,
  TriangleAlert,
} from "lucide-react";
import {
  call,
  skillStatus,
  useRead,
  stamp,
  values,
  type Adapter,
  type Save,
  type Snapshot,
  type Start,
} from "./api";
import { Alert, Avatar, Badge, Card, Empty, Field } from "./ui";
import { useText } from "./i18n";
import type { Open, Page } from "./navigation";
import type { Agent, Task, Run, Schedule, EventRow } from "./generated";
import { Submit } from "./Editor";
import { Appearance } from "./Preferences";
import { Permissions } from "./Permissions";
import { Connections } from "./Connections";
import { Spending } from "./Spending";
import { Engineering } from "./Engineering";
import { Pilot } from "./Pilot";
import { Team } from "./Team";
import { Brief, DecisionRow, decisions } from "./Brief";
import { ActivityHistory } from "./ActivityHistory";
import { costFor, runtimeOf } from "./usage";

function Next({
  workspace,
  schedules,
  open,
}: {
  workspace: string;
  schedules: Schedule[];
  open: Open;
}) {
  const t = useText();
  const enabled = schedules.filter((s) => s.enabled).slice(0, 32);
  const times = useQueries({
    queries: enabled.map(({ id }) => ({
      queryKey: [workspace, "next", { id }],
      queryFn: () => call<Start[]>(workspace, "next", { id }),
      refetchInterval: 60000,
    })),
  });
  const next = times
    .flatMap((q, i) =>
      (q.data ?? []).map((slot) => ({ slot, record: enabled[i] })),
    )
    .sort((a, b) => a.slot.utc - b.slot.utc)
    .slice(0, 4);
  if (!enabled.length) return <Empty label="No schedules enabled" />;
  return (
    <>
      <Alert error={times.find((q) => q.error)?.error} />
      {next.map(({ slot, record }) => (
        <button
          key={record.id + slot.utc}
          className="row"
          onClick={() => open({ kind: "schedule", record })}
        >
          <Clock3 />
          <span>
            {record.agent}
            <small>
              {slot.local} · {record.zone}
            </small>
          </span>
        </button>
      ))}
      {!next.length && (
        <Empty
          label={times.some((q) => q.isPending) ? "Loading…" : "No results"}
        />
      )}
      <small>
        {t("Next starts")} · {enabled.length} / {schedules.length}
      </small>
    </>
  );
}

function Settings({
  workspace,
  s,
  open,
  save,
}: {
  workspace: string;
  s: Snapshot;
  open: Open;
  save: Save;
}) {
  const t = useText();
  const health = useRead<{ version: string; root: string }>(workspace, [
    "doctor",
    {},
  ]);
  const catalog = useRead<Adapter[]>(workspace, ["catalog", {}]);
  const sections = [
    ["device", "Device"],
    ["team", "Team"],
    ["access", "Access and limits"],
    ["providers", "Connections"],
    ["git", "Git"],
    ["data", "Data and recovery"],
    ["runtimes", "Runtime"],
  ];
  return (
    <>
      <nav className="settings-nav" aria-label={t("Jump to settings")}>
        {sections.map(([key, label]) => (
          <button
            key={key}
            aria-controls={"settings-" + key}
            onClick={() => {
              const el = document.getElementById("settings-" + key);
              el?.focus({ preventScroll: true });
              el?.scrollIntoView?.({ block: "start" });
            }}
          >
            {t(label)}
          </button>
        ))}
      </nav>
      <div className="columns settings">
        <div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-device"
            role="group"
            aria-label={t("Device")}
          >
            <Appearance />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-team"
            role="group"
            aria-label={t("Team")}
          >
            <Team workspace={workspace} />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-access"
            role="group"
            aria-label={t("Access and limits")}
          >
            <Permissions s={s} save={save} />
            <Card title="Budget">
              <p>
                {t("Monthly runs")} · {s.used} / {s.limit} UTC
              </p>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void save("budget", values(e.currentTarget)("limit"));
                }}
              >
                <Field
                  name="limit"
                  kind="number"
                  label="Run limit"
                  value={s.limit}
                  required
                />
                <button>{t("Save")}</button>
              </form>
            </Card>
            <Spending s={s} save={save} />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-providers"
            role="group"
            aria-label={t("Connections")}
          >
            <Connections s={s} save={save} workspace={workspace} />
          </div>
        </div>
        <div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-data"
            role="group"
            aria-label={t("Data and recovery")}
          >
            <Card title="Diagnostics">
              <Alert error={health.error} />
              {health.isPending && <p role="status">{t("Loading…")}</p>}
              {health.data && (
                <dl className="facts">
                  <dt>{t("Version")}</dt>
                  <dd>{health.data.version}</dd>
                  <dt>{t("Data folder")}</dt>
                  <dd>{health.data.root}</dd>
                </dl>
              )}
              <p>
                {t("Backups contain workspace data. Store them privately.")}
              </p>
              <div className="actions">
                <button onClick={() => save("backup", {})}>
                  {t("Backup")}
                </button>
                <button
                  className="danger"
                  onClick={() => open({ kind: "emergency" })}
                >
                  {t("Emergency stop")}
                </button>
              </div>
            </Card>
            <Card title="Workspace">
              <button onClick={() => save("export-template", {})}>
                {t("Export template")}
              </button>
              <details>
                <summary>{t("Restore backup")}</summary>
                <p>
                  {t(
                    "Restore replaces this workspace and pauses its runs. Type the workspace ID to confirm.",
                  )}
                </p>
                <Submit
                  command={(pick) => ["restore", pick("id", "confirm")]}
                  save={save}
                  label="Restore backup"
                  confirm
                >
                  <Field name="id" label="Backup ID" required />
                  <Field name="confirm" label="Workspace ID" required />
                </Submit>
              </details>
            </Card>
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-git"
            role="group"
            aria-label="Git"
          >
            <Card title="Git">
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void save("inspect", values(e.currentTarget)("path"));
                }}
              >
                <Field name="path" label="Repository folder" required />
                <button>{t("Preview")}</button>
              </form>
            </Card>
            <Engineering {...{ s, workspace, save }} />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-runtimes"
            role="group"
            aria-label={t("Runtime")}
          >
            <Card title="Runtime">
              <Alert error={catalog.error} />
              {catalog.isPending && <p role="status">{t("Loading…")}</p>}
              {catalog.data?.map((item) => (
                <div key={item.id} className="block">
                  <strong>{t(item.label)}</strong> <Badge>{item.mode}</Badge>
                  <p>{t(item.detail)}</p>
                </div>
              ))}
            </Card>
          </div>
        </div>
      </div>
    </>
  );
}

export function Pages({
  workspace,
  s,
  page,
  query,
  open,
  save,
  go,
}: {
  workspace: string;
  s: Snapshot;
  page: Page;
  query: string;
  open: Open;
  save: Save;
  go: (p: Page) => void;
}) {
  const t = useText();
  const [alternate, view] = useState(false);
  const [filter, search] = useState("");
  const matches = (item: unknown) =>
    JSON.stringify(item)
      .toLowerCase()
      .includes((query || filter).toLowerCase());
  const agents = s.agents.filter((a) => a.kind === "agent");
  const pending = decisions(s);
  const review = (item: (typeof pending)[number]) => (
    <DecisionRow key={item.id} {...{ item, open }} />
  );
  const active = s.tasks.filter((a) => a.status !== "done");
  const stats = [
    ["Open tasks", active.length, ClipboardList, "Work"],
    ["Needs review", pending.length, Inbox, "Inbox"],
    [
      "Active agents",
      agents.filter((a) => a.status === "active").length,
      Bot,
      "Agents",
    ],
    ["Monthly runs", s.used + " / " + s.limit, History, "Settings"],
  ] as const;
  const task = (a: Task) => (
    <button
      className="row"
      key={a.id}
      onClick={() => open({ kind: "work", record: a })}
    >
      <span className="priority" data-priority={a.priority} />
      <span className="grow">
        {a.title}
        <small>
          {[a.id, t(a.priority.toLowerCase()), a.due, a.owner]
            .filter(Boolean)
            .join(" · ")}
        </small>
      </span>
      <Badge>{a.status}</Badge>
      {a.owner && (
        <span title={a.owner}>
          <Avatar id={a.owner} />
        </span>
      )}
      <ChevronRight />
    </button>
  );
  const agent = (a: Agent) => (
    <button
      className="row"
      key={a.id}
      onClick={() =>
        open({ kind: "agent", record: a, human: a.kind === "human" })
      }
    >
      <Avatar id={a.id} />
      <span className="grow">
        {a.name}
        <small>
          {[
            a.id,
            a.role,
            a.department,
            a.manager && t("Manager") + " · " + a.manager,
          ]
            .filter(Boolean)
            .join(" / ")}
        </small>
      </span>
      <Badge>{a.kind === "human" ? "human" : a.runtime}</Badge>
      <Badge>{a.status}</Badge>
      <ChevronRight />
    </button>
  );
  const attempts = useMemo(
    () => new Map(s.attempts?.map((a) => [a.run + "/" + a.number, a])),
    [s.attempts],
  );
  const run = (r: Run) => {
    const attempt = attempts.get(r.id + "/" + r.attempt);
    const runtime = runtimeOf(s, r, attempt ?? null);
    return (
      <button
        className="row"
        key={r.id}
        onClick={() => open({ kind: "run", record: r })}
      >
        <Avatar id={r.agent} />
        <span className="grow">
          {r.task} · {r.agent}
          <small>
            {stamp(r.created)} · {runtime} · #{r.attempt} ·{" "}
            {costFor(t, runtime, attempt?.cost)}
          </small>
        </span>
        <Badge>{r.status}</Badge>
        <Badge>{r.decision}</Badge>
        <ChevronRight />
      </button>
    );
  };
  const event = (a: EventRow, i: number) => (
    <button
      key={i}
      className="row"
      onClick={() => open({ kind: "event", record: a })}
    >
      <ActivityDot />
      <span className="grow">
        {t(a.action)}
        <small>
          {a.actor} · {stamp(a.at)}
        </small>
      </span>
      <ArrowUpRight />
    </button>
  );
  const events = s.events.slice().sort((a, b) => b.at - a.at);
  const list = (items: ReactNode[]) => (
    <div className="surface">{items.length ? items : <Empty />}</div>
  );
  const modes = (first: string, second: string) => (
    <div className="modes">
      <button aria-pressed={!alternate} onClick={() => view(false)}>
        <List />
        {t(first)}
      </button>
      <button aria-pressed={alternate} onClick={() => view(true)}>
        {second === "Chart" ? <Network /> : <Columns3 />}
        {t(second)}
      </button>
    </div>
  );
  const entries = (p: Page): ReactNode[] => {
    switch (p) {
      case "Organization":
      case "Agents":
        return (p === "Organization" ? s.agents : agents)
          .filter(matches)
          .map(agent);
      case "Work":
        return s.tasks.filter(matches).map(task);
      case "Activity":
        return [...s.runs].reverse().filter(matches).map(run);
      case "Inbox":
        return [
          ...pending.filter((item) => matches(item.panel)).map(review),
          ...s.messages
            .filter(matches)
            .sort((a, b) => Number(a.ack) - Number(b.ack))
            .map((m) => (
              <div className="block" key={m.id}>
                <strong>
                  {m.task} → {m.agent}
                </strong>{" "}
                · {m.due}
                <p>{m.text}</p>
                {m.ack ? (
                  <span>
                    <CheckCheck /> {t("Acknowledged")}
                  </span>
                ) : (
                  <button onClick={() => save("ack", { id: m.id })}>
                    {t("Acknowledge")}
                  </button>
                )}
              </div>
            )),
        ];
      case "Skills":
        return [...s.skills]
          .reverse()
          .filter(matches)
          .map((a) => (
            <button
              className="row"
              key={a.id + a.digest}
              onClick={() => open({ kind: "skill", record: a })}
            >
              <span className="grow">
                {a.name}
                <small>
                  {a.id} · {a.digest.slice(0, 10)} · {a.description}
                </small>
                <small>{a.path}</small>
              </span>
              <Badge>{skillStatus(s, a)}</Badge>
              <Eye />
            </button>
          ));
      case "Memory":
        return s.notes
          .filter((n) => n.status !== "deleted" && matches(n))
          .sort((a, b) => Number(b.pinned) - Number(a.pinned))
          .map((n) => (
            <button
              key={n.id}
              className="row"
              onClick={() => open({ kind: "note", record: n })}
            >
              <span className="grow">
                {n.pinned ? "★ " : ""}
                {n.text.slice(0, 180)}
                <small>
                  {["shared", "private"].includes(n.scope)
                    ? t(n.scope)
                    : n.scope}{" "}
                  · {n.source} · {n.confidence}
                </small>
              </span>
              <Badge>{n.status}</Badge>
              <ChevronRight />
            </button>
          ));
      case "Schedules":
        return s.schedules.filter(matches).map((a) => (
          <button
            key={a.id}
            className="row"
            onClick={() => open({ kind: "schedule", record: a })}
          >
            <Clock3 />
            <span className="grow">
              {a.agent} · {a.time} · {a.zone}
              <small>
                {a.id} · {a.task} · {a.rule} · v{a.revision}
              </small>
            </span>
            <Badge>{a.enabled ? "enabled" : "disabled"}</Badge>
            <ChevronRight />
          </button>
        ));
      case "Workflows":
        return s.board.flows.filter(matches).map((a) => (
          <button
            key={a.id}
            className="row"
            onClick={() => open({ kind: "flow", record: a })}
          >
            <span className="grow">
              {a.name}
              <small>{a.steps.map((st) => st.title).join(" → ")}</small>
            </span>
            <Badge>{a.status}</Badge>
            <ChevronRight />
          </button>
        ));
      case "Outbox":
        return s.board.posts.filter(matches).map((a) => (
          <button
            key={a.id}
            className="row"
            onClick={() => open({ kind: "post", record: a })}
          >
            <span className="grow">
              {a.title}
              <small>
                {a.destination} · v{a.revision}
              </small>
            </span>
            <Badge>{a.status}</Badge>
            <ChevronRight />
          </button>
        ));
      default:
        return [];
    }
  };
  if (query) {
    const pages: Page[] = [
      "Organization",
      "Work",
      "Inbox",
      "Activity",
      "Skills",
      "Memory",
      "Schedules",
      "Workflows",
      "Outbox",
    ];
    const groups = pages
      .map((p) => [p, entries(p)] as const)
      .filter(([, items]) => items.length);
    return groups.length ? (
      groups.map(([p, items]) => (
        <Card key={p} title={p} open={() => go(p)}>
          {items}
        </Card>
      ))
    ) : (
      <Empty label="No results" />
    );
  }
  if (page === "Today")
    return (
      <>
        <div className="stats">
          {stats.map(([label, count, Icon, target]) => (
            <button key={label} onClick={() => go(target)}>
              <span>
                <Icon />
              </span>
              <div>
                <small>{t(label)}</small>
                <b>{count}</b>
              </div>
            </button>
          ))}
        </div>
        <div className="columns">
          <div>
            <section className="brief">
              <header>
                <h2>
                  <ClipboardList />
                  {t("Daily brief")}
                </h2>
                <span className="badge">{workspace}</span>
              </header>
              <Brief s={s} open={open} items={pending} />
            </section>
            <Card title="Open tasks" open={() => go("Work")}>
              {active.length ? active.slice(0, 6).map(task) : <Empty />}
            </Card>
            <Card title="Needs review" open={() => go("Inbox")}>
              {pending.length ? (
                pending.slice(0, 4).map(review)
              ) : (
                <Empty label="No pending decisions" />
              )}
            </Card>
          </div>
          <div>
            <Card title="Next starts" open={() => go("Schedules")}>
              <Next {...{ workspace, open, schedules: s.schedules }} />
            </Card>
            <Card title="Recent changes" open={() => go("Activity")}>
              {events.length ? events.slice(0, 6).map(event) : <Empty />}
            </Card>
          </div>
        </div>
      </>
    );
  if (page === "Settings")
    return <Settings {...{ s, workspace, open, save }} />;
  function tree(parent: string): ReactNode {
    return s.agents
      .filter((a) => a.manager === parent && a.id !== parent)
      .map((a) => (
        <div className="tree" key={a.id}>
          {agent(a)}
          {tree(a.id)}
        </div>
      ));
  }
  return (
    <>
      <div className="tools">
        <input
          type="search"
          aria-label={t("Filter")}
          placeholder={t("Filter")}
          value={filter}
          onChange={(e) => search(e.target.value)}
        />
        {page === "Work" && modes("List", "Board")}
        {page === "Organization" && !filter && modes("List", "Chart")}
        {page === "Activity" && modes("Activity", "History")}
      </div>
      {page === "Outbox" && (
        <>
          <p className="warn">
            <TriangleAlert />
            {t("Manual delivery only")}
          </p>
          <Pilot
            key={workspace}
            workspace={workspace}
            posts={s.board.posts}
            open={open}
          />
        </>
      )}
      {page === "Schedules" && (
        <details>
          <summary>{t("Preview")}</summary>
          <Submit
            command={(pick) => ["schedule-preview", pick("date")]}
            label="Preview"
            save={save}
          >
            <Field label="Date" name="date" kind="date" required />
          </Submit>
        </details>
      )}
      {page === "Work" && alternate ? (
        <div className="kanban">
          {["open", "claimed", "done"].map((status) => (
            <Card key={status} title={status}>
              {s.tasks
                .filter((a) => matches(a) && a.status === status)
                .map(task)}
            </Card>
          ))}
        </div>
      ) : page === "Organization" && alternate && !filter ? (
        <div className="surface">
          {tree("")}
          {!s.agents.some((a) => !a.manager) && tree("owner")}
        </div>
      ) : page === "Activity" && alternate ? (
        <ActivityHistory
          key={workspace}
          {...{ workspace, save, matches, event }}
        />
      ) : (
        list(entries(page))
      )}
    </>
  );
}
function ActivityDot() {
  return <i className="dot" />;
}
