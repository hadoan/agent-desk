import { lazy, Suspense, useMemo, useState, type ReactNode } from "react";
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
import { call, skillStatus, type Save, type Snapshot } from "./api";
import { Alert, Avatar, Badge, Card, Empty, Field } from "./ui";
import { useEventText, useStamp, useText } from "./i18n";
import type { Open, Page } from "./navigation";
import type { Agent, Task, Run, Schedule, EventRow } from "./generated";
import { Submit } from "./Editor";
import { HandoffRecord } from "./TaskHandoff";
import { LiveTeam, OwnerQueue, OwnerRow, actionName } from "./LiveTeam";
import { Handoffs } from "./Handoffs";
import { Browser } from "./Browser";
import { Pilot } from "./Pilot";
import { Brief, DecisionRow, decisions, type Decision } from "./Brief";
import { ActivityHistory } from "./ActivityHistory";
import { costFor, runtimeName, runtimeOf, runStatus } from "./usage";
import { useWindowRows, type RowScope } from "./workspace";
import { Pagination, combine, rows, type RowSource } from "./Pagination";

const Settings = lazy(() => import("./Settings"));
const Objectives = lazy(() => import("./Objectives"));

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
      queryFn: () => call(workspace, "next", { id }),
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

// Traverse the organization once, keeping the manager visible on each agent
// row even when a page break falls in the middle of a reporting chain.
function hierarchy(agents: Agent[]) {
  const children = new Map<string, Agent[]>();
  const byId = new Set(agents.map((a) => a.id));
  const roots: Agent[] = [];
  for (const a of agents) {
    if (!byId.has(a.manager) || a.manager === a.id) roots.push(a);
    else {
      const reports = children.get(a.manager) ?? [];
      reports.push(a);
      children.set(a.manager, reports);
    }
  }
  const order: { agent: Agent; depth: number }[] = [];
  const seen = new Set<string>();
  for (const root of [...roots, ...agents]) {
    if (seen.has(root.id)) continue;
    const stack = [{ agent: root, depth: 0 }];
    while (stack.length) {
      const current = stack.pop()!;
      if (seen.has(current.agent.id)) continue;
      seen.add(current.agent.id);
      order.push(current);
      const reports = children.get(current.agent.id) ?? [];
      for (let i = reports.length - 1; i >= 0; i--)
        stack.push({ agent: reports[i], depth: current.depth + 1 });
    }
  }
  return order;
}

type InboxItem = Decision | import("./generated").OwnerAction;
function inboxItems(
  items: Decision[],
  live: PageProps["live"],
  matches: (item: unknown) => boolean,
  t: (s: string) => string,
): InboxItem[] {
  return [
    ...items.filter((item) => matches(item.panel)),
    ...(live?.actions ?? []).filter((a) => matches([a, t(actionName(a))])),
  ];
}

type PageProps = {
  workspace: string;
  s: Snapshot;
  page: Page;
  query: string;
  open: Open;
  save: Save;
  go: (p: Page, id?: string, receipt?: string) => void;
  receipt?: string;
  focus?: string;
  live?: import("./generated").Brief;
  liveError?: unknown;
};
type ContentProps = PageProps & {
  filter: string;
  alternate: boolean;
  reset: string;
};

function matcher(term: string) {
  const needle = term.toLowerCase();
  return (item: unknown) =>
    !needle || JSON.stringify(item).toLowerCase().includes(needle);
}

export function Pages(props: PageProps) {
  const { workspace, page, query, s } = props;
  const t = useText();
  const [alternate, view] = useState(false);
  const [filter, search] = useState("");
  const reset = JSON.stringify([workspace, page, query, filter, alternate]);
  if (!query && page === "Live team")
    return <LiveTeam key={props.focus} {...props} />;
  if (!query && page === "Handoffs")
    return (
      <Handoffs
        key={JSON.stringify([workspace, props.focus])}
        focus={props.focus}
        workspace={workspace}
        save={props.save}
      />
    );
  if (!query && page === "Browser")
    return <Browser key={workspace} workspace={workspace} />;
  if (!query && page === "Objectives")
    return (
      <Suspense fallback={<p role="status">{t("Loading…")}</p>}>
        <Objectives
          focus={props.focus}
          receipt={props.receipt}
          key={JSON.stringify([workspace, props.focus, props.receipt])}
          workspace={workspace}
          open={props.open}
          paused={s.paused}
        />
      </Suspense>
    );
  const scope = query
    ? "search"
    : page === "Work"
      ? "work"
      : page === "Activity" && !alternate
        ? "activity"
        : page === "Memory"
          ? "memory"
          : page === "Inbox"
            ? "handoffs"
            : undefined;
  const content = { ...props, filter, alternate, reset };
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

  return (
    <>
      {!query && page !== "Today" && page !== "Settings" && (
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
      )}
      {!query && page === "Inbox" && <Alert error={props.liveError} />}
      {s.window && scope ? (
        <WindowPage key={reset} {...content} scope={scope} />
      ) : (
        <PageBody {...content} />
      )}
    </>
  );
}

// Keep the controls mounted during page turns. Only the previous total is
// retained while loading, never rows from a different page, token or query.
function WindowPage(props: ContentProps & { scope: RowScope }) {
  const { workspace, s, scope, query, filter, alternate, page } = props;
  const t = useText();
  const [position, setPosition] = useState({ offset: 0, total: 0 });
  // Inbox shares one pager across the overview's deadline-ordered decisions
  // and the engine's unread-first handoffs. Only messages use remote offsets.
  const matches = matcher(filter);
  const pending =
    scope === "handoffs"
      ? inboxItems(decisions(s), props.live, matches, t)
      : [];
  const remote = (index: number) => Math.max(0, index - pending.length);
  const result = useWindowRows(
    workspace,
    s.window?.token,
    scope,
    query || filter,
    remote(position.offset),
  );
  const current =
    result.isPlaceholderData || result.isError ? undefined : result.data;
  const total = current?.window
    ? pending.length + current.window.total
    : position.total;
  const label = t(
    query ? "Search workspace" : page === "Work" && alternate ? "Board" : page,
  );
  return (
    <Pagination
      total={total}
      label={label}
      onOffsetChange={(offset) => setPosition({ offset, total })}
    >
      {(start, end) => {
        if (result.isError)
          return (
            <>
              <Alert error={result.error} />
              <button onClick={() => void result.refetch()}>
                {t("Retry")}
              </button>
            </>
          );
        // After a shrink the engine can clamp the messages to a different
        // page boundary. Wait for Pagination to request the combined start.
        if (!current || current.window?.offset !== remote(start))
          return <p role="status">{t("Loading…")}</p>;
        if (scope !== "handoffs")
          return <PageBody {...props} s={current} indexed />;
        const messages = current.messages.slice(0, remote(end) - remote(start));
        return (
          <PageBody
            {...props}
            s={{ ...current, messages }}
            indexed
            inboxDecisions={pending.slice(start, end)}
          />
        );
      }}
    </Pagination>
  );
}

function PageBody({
  workspace,
  s,
  page,
  query,
  open,
  save,
  go,
  filter,
  alternate,
  reset,
  indexed = false,
  inboxDecisions,
  live,
  liveError,
}: ContentProps & { indexed?: boolean; inboxDecisions?: InboxItem[] }) {
  const stamp = useStamp();
  const t = useText();
  const eventText = useEventText();
  const matches = matcher(query || filter);
  const selected = <T,>(items: T[]) =>
    indexed ? items : items.filter(matches);
  const agents = indexed ? [] : s.agents.filter((a) => a.kind === "agent");
  const pending =
    !indexed && (query || page === "Today" || page === "Inbox")
      ? decisions(s)
      : [];
  const review = (item: (typeof pending)[number]) => (
    <DecisionRow key={item.id} {...{ item, open }} />
  );
  const active =
    page === "Today" && !query
      ? s.tasks.filter((a) => a.status !== "done")
      : [];
  const stats = [
    [
      "Open tasks",
      s.window?.open_tasks ?? active.length,
      ClipboardList,
      "Work",
    ],
    [
      "Needs review",
      pending.length + (live?.actions?.length ?? 0),
      Inbox,
      "Inbox",
    ],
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
    <div key={a.id} className="person-links">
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
              a.skills?.join(", "),
            ]
              .filter(Boolean)
              .join(" / ")}
          </small>
        </span>
        <Badge>{a.kind === "human" ? "human" : runtimeName(a.runtime)}</Badge>
        <Badge>{a.status}</Badge>
        <ChevronRight />
      </button>
      <button
        aria-label={t("Agent home") + " · " + a.name}
        onClick={() => go("Live team", a.id)}
      >
        {t("Agent home")}
      </button>
    </div>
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
            {stamp(r.created)} · {t(runtimeName(runtime))} · #{r.attempt} ·{" "}
            {costFor(t, runtime, attempt?.cost)}
          </small>
        </span>
        <Badge>{runStatus(r)}</Badge>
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
        {eventText(a.action)}
        <small>
          {a.actor} · {stamp(a.at)}
        </small>
      </span>
      <ArrowUpRight />
    </button>
  );
  const events =
    page === "Today" && !query
      ? s.events.slice().sort((a, b) => b.at - a.at)
      : [];
  const list = (items: ReactNode[]) => (
    <div className="surface">{items.length ? items : <Empty />}</div>
  );
  // An indexed response is already a single ordered page. Only the local
  // fallback needs to slice full collections and render its own controls.
  function display(
    label: string,
    total: number,
    render: (start: number, end: number) => ReactNode,
  ) {
    if (indexed) return render(0, total);
    return (
      <Pagination key={reset} total={total} label={label}>
        {render}
      </Pagination>
    );
  }
  const entries = (p: Page): RowSource => {
    switch (p) {
      case "Organization":
      case "Agents":
        return rows(selected(p === "Organization" ? s.agents : agents), agent);
      case "Work":
        return rows(selected(s.tasks), task);
      case "Activity":
        return rows(indexed ? s.runs : s.runs.filter(matches).reverse(), run);
      case "Inbox":
        return combine([
          rows(
            inboxDecisions ??
              inboxItems(pending, query ? undefined : live, matches, t),
            (item) =>
              "panel" in item ? (
                review(item)
              ) : (
                <OwnerRow
                  key={item.kind + item.id}
                  a={item}
                  {...{ workspace, s, open, go }}
                />
              ),
          ),
          rows(
            indexed
              ? s.messages
              : s.messages
                  .filter(matches)
                  .sort((a, b) => Number(a.ack) - Number(b.ack)),
            (m) => (
              <div className="block" key={m.id}>
                <HandoffRecord message={m} />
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
            ),
          ),
        ]);
      case "Skills":
        return rows(
          indexed ? s.skills : s.skills.filter(matches).reverse(),
          (a) => (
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
          ),
        );
      case "Memory":
        return rows(
          indexed
            ? s.notes
            : s.notes
                .filter((n) => n.status !== "deleted" && matches(n))
                .sort((a, b) => Number(b.pinned) - Number(a.pinned)),
          (n) => (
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
          ),
        );
      case "Schedules":
        return rows(selected(s.schedules), (a) => (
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
        return rows(selected(s.board.flows), (a) => (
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
        return rows(selected(s.board.posts), (a) => (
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
        return combine([]);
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
    const results = combine(
      pages.map((p): RowSource => {
        const source = entries(p);
        return {
          total: source.total,
          render: (start, end) => [
            <Card key={p} title={p} open={() => go(p)}>
              {source.render(start, end)}
            </Card>,
          ],
        };
      }),
    );
    return results.total ? (
      display(t("Search workspace"), results.total, results.render)
    ) : (
      <Empty label="No results" />
    );
  }
  if (page === "Today")
    return (
      <>
        <div className="stats">
          {stats.map(([label, count, Icon, target]) => (
            <button
              key={label}
              aria-label={t(label) + " " + count}
              onClick={() => go(target)}
            >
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
              <Brief
                extra={live?.actions?.length}
                key={workspace}
                s={s}
                open={open}
                items={pending}
              />
            </section>
            <OwnerQueue
              {...{ workspace, s, open, go, live, liveError }}
              compact
            />
            <Card title="Open tasks" open={() => go("Work")}>
              {active.length ? active.slice(0, 6).map(task) : <Empty />}
            </Card>
            {(pending.length > 0 || !live?.actions?.length) && (
              <Card title="Needs review" open={() => go("Inbox")}>
                {pending.length ? (
                  pending.slice(0, 4).map(review)
                ) : (
                  <Empty label="No pending decisions" />
                )}
              </Card>
            )}
          </div>
          <div>
            <LiveTeam
              {...{ workspace, s, open, go, live, liveError }}
              compact
            />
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
    return (
      <Suspense fallback={<p role="status">{t("Loading…")}</p>}>
        <Settings {...{ s, workspace, open, save }} />
      </Suspense>
    );
  function content() {
    if (page === "Activity" && alternate)
      return (
        <ActivityHistory
          key={workspace}
          {...{ workspace, save, matches, event }}
        />
      );
    if (page === "Work" && alternate) {
      const tasks = selected(s.tasks);
      return display(t("Board"), tasks.length, (start, end) => {
        const visible = indexed ? tasks : tasks.slice(start, end);
        return (
          <div className="kanban">
            {["open", "claimed", "done"].map((status) => (
              <Card key={status} title={status}>
                {visible.filter((a) => a.status === status).map(task)}
              </Card>
            ))}
          </div>
        );
      });
    }
    if (page === "Organization" && alternate && !filter) {
      const order = hierarchy(s.agents);
      return (
        <Pagination key={reset} total={order.length} label={t("Chart")}>
          {(start, end) =>
            list(
              order.slice(start, end).map(({ agent: a, depth }) => (
                <div
                  className="tree"
                  key={a.id}
                  style={{
                    marginInlineStart: "min(" + depth * 1.25 + "rem, 24%)",
                  }}
                >
                  {agent(a)}
                </div>
              )),
            )
          }
        </Pagination>
      );
    }
    const source = entries(page);
    return display(t(page), source.total, (start, end) =>
      list(source.render(start, end)),
    );
  }
  return (
    <>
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
      {content()}
    </>
  );
}
function ActivityDot() {
  return <i className="dot" />;
}
