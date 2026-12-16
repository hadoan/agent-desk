import { useEffect, useRef, useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  Bot,
  BookOpen,
  CalendarClock,
  ChartNoAxesGantt,
  ChevronDown,
  Database,
  FolderKanban,
  Inbox,
  LibraryBig,
  Menu,
  Network,
  Pause,
  Play,
  Plus,
  RefreshCw,
  Search,
  Send,
  Settings,
  Sun,
  Workflow,
  X,
  type LucideIcon,
} from "lucide-react";
import { call, useRead, type Args, type Snapshot } from "./api";
import { Alert, Avatar, Brand, Modal } from "./ui";
import { useText } from "./i18n";
import { Pages } from "./Pages";
import { Editor } from "./Editor";
import type { Page, Panel } from "./navigation";

const navigation: [string, [Page, LucideIcon][]][] = [
  [
    "Overview",
    [
      ["Today", Sun],
      ["Work", FolderKanban],
      ["Inbox", Inbox],
      ["Outbox", Send],
    ],
  ],
  [
    "Team",
    [
      ["Organization", Network],
      ["Agents", Bot],
      ["Skills", LibraryBig],
      ["Memory", BookOpen],
    ],
  ],
  [
    "Automation",
    [
      ["Schedules", CalendarClock],
      ["Workflows", Workflow],
      ["Activity", Activity],
    ],
  ],
];
const create: Partial<Record<Page, [string, Panel]>> = {
  Today: ["New task", { kind: "task" }],
  Work: ["New task", { kind: "task" }],
  Organization: ["Add person", { kind: "agent", human: true }],
  Agents: ["New agent", { kind: "agent" }],
  Skills: ["New skill", { kind: "skill" }],
  Memory: ["New note", { kind: "note" }],
  Schedules: ["New schedule", { kind: "schedule" }],
  Workflows: ["New workflow", { kind: "flow" }],
  Outbox: ["New draft", { kind: "post" }],
};
export function Desk({
  workspace,
  spaces,
  select,
  picker,
}: {
  workspace: string;
  spaces: string[];
  select: (id: string) => void;
  picker: ReactNode;
}) {
  const t = useText();
  const state = useRead<Snapshot>(workspace, "state", {}, 3000);
  const client = useQueryClient();
  const [page, go] = useState<Page>("Today");
  const [panel, set] = useState<Panel>();
  const [error, fail] = useState<unknown>();
  const [busy, wait] = useState(false);
  const [query, filter] = useState("");
  const [menu, toggle] = useState(false);
  const [notice, notify] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const content = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (content.current) content.current.scrollTop = 0;
  }, [page, workspace]);
  useEffect(() => {
    const handle = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key === "k" && !panel) {
        e.preventDefault();
        search.current?.focus();
        search.current?.select();
      }
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, [panel]);
  useEffect(() => {
    if (!notice) return;
    const id = setTimeout(() => notify(""), 3200);
    return () => clearTimeout(id);
  }, [notice]);
  function open(p?: Panel) {
    if (!busy) {
      fail(undefined);
      set(p);
    }
  }
  function navigate(p: Page) {
    go(p);
    toggle(false);
    filter("");
    open();
  }
  async function save(action: string, args: Args = {}) {
    if (busy) return;
    wait(true);
    fail(undefined);
    try {
      const result = await call(workspace, action, args);
      await client.invalidateQueries({ queryKey: [workspace] });
      if (
        [
          "inspect",
          "backup",
          "doctor",
          "post_report",
          "schedule-preview",
          "export-template",
          "export-memory",
          "export-skill",
          "note-history",
          "skill-test",
        ].includes(action)
      )
        set({ kind: "response", value: result });
      else {
        set(undefined);
        if (action === "start") {
          go("Activity");
          filter("");
        }
        notify(t("Saved"));
      }
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  const s = state.data;
  const pending = s
    ? s.messages.filter((m) => !m.ack).length +
      s.runs.filter((r) => r.decision === "pending" || r.status === "manual")
        .length
    : 0;
  const add = create[page];
  const nav = (item: Page, Icon: LucideIcon) => (
    <button
      key={item}
      aria-current={page === item ? "page" : undefined}
      onClick={() => navigate(item)}
    >
      <Icon />
      {t(item)}
      {item === "Inbox" && pending > 0 && <b>{pending}</b>}
    </button>
  );
  return (
    <div className="shell">
      <aside data-open={menu}>
        <Brand />
        <label className="switch">
          <Avatar id={workspace} />
          <select
            aria-label={t("Workspace")}
            value={workspace}
            onChange={(e) => select(e.target.value)}
          >
            {Array.from(new Set([...spaces, workspace])).map((id) => (
              <option key={id}>{id}</option>
            ))}
            <option value="">+ {t("New workspace")}</option>
          </select>
          <ChevronDown />
        </label>
        <nav>
          {navigation.map(([heading, items]) => (
            <div key={heading}>
              <h3>{t(heading)}</h3>
              {items.map(([name, Icon]) => nav(name, Icon))}
            </div>
          ))}
        </nav>
        <footer>
          {nav("Settings", Settings)}
          <button onClick={() => void call(workspace, "quit")}>
            <X />
            {t("Quit")}
          </button>
          <span className="local">
            <Database />
            {t("Local only")}
          </span>
        </footer>
      </aside>
      {menu && (
        <button
          className="shade"
          aria-label={t("Close")}
          onClick={() => toggle(false)}
        />
      )}
      <div className="content" ref={content}>
        <div className="bar">
          <button
            className="mobile flat"
            onClick={() => toggle(!menu)}
            aria-label={t("Menu")}
          >
            <Menu />
          </button>
          <label className="search">
            <Search />
            <input
              ref={search}
              type="search"
              aria-label={t("Search workspace")}
              placeholder={t("Search workspace")}
              value={query}
              onChange={(e) => filter(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") filter("");
              }}
            />
            <kbd>Ctrl K</kbd>
          </label>
          {picker}
          <button
            className="flat"
            onClick={() => state.refetch()}
            aria-label={t("Retry")}
          >
            <RefreshCw />
          </button>
          {s && (
            <button
              disabled={busy}
              onClick={() => save(s.paused ? "resume" : "pause-all")}
            >
              {s.paused ? <Play /> : <Pause />}
              {t(s.paused ? "Resume" : "Pause all")}
            </button>
          )}
        </div>
        <main>
          {state.isError && (
            <>
              <p>{t("Unable to refresh. Information may be stale.")}</p>
              <Alert error={state.error} />
            </>
          )}
          {!panel && <Alert error={error} />}
          {state.isPending && <p>{t("Loading…")}</p>}
          {s && (
            <>
              <div className="heading">
                <div>
                  <h1>{query ? t("Search workspace") : t(page)}</h1>
                  {page === "Today" && !query && (
                    <small>
                      {new Date().toLocaleString(
                        document.documentElement.lang,
                        {
                          weekday: "long",
                          month: "long",
                          day: "numeric",
                          hour: "2-digit",
                          minute: "2-digit",
                        },
                      )}
                    </small>
                  )}
                </div>
                {!query && add && (
                  <button className="primary" onClick={() => open(add[1])}>
                    <Plus />
                    {t(add[0])}
                  </button>
                )}
              </div>
              {s.paused && (
                <p className="warn">
                  <ChartNoAxesGantt />
                  {t("Paused")}
                </p>
              )}
              <Pages
                key={query ? "search" : page}
                {...{ workspace, s, page, query, open, save }}
                go={navigate}
              />
              {panel && (
                <Modal
                  key={panel.kind + ("record" in panel ? panel.record?.id : "")}
                  title={
                    t(
                      {
                        agent:
                          panel.kind === "agent" && panel.human
                            ? "Organization"
                            : "Agent",
                        task: "Task",
                        work: "Task",
                        run: "Activity",
                        skill: "Skill",
                        note: "Note",
                        schedule: "Schedules",
                        flow: "Workflows",
                        post: "Outbox",
                        event: "Activity",
                        emergency: "Emergency stop",
                        response: "Result",
                      }[panel.kind],
                    ) +
                    " · " +
                    workspace
                  }
                  close={() => open()}
                >
                  <fieldset disabled={busy}>
                    <Editor {...{ workspace, s, panel, save, open }} />
                  </fieldset>
                  <Alert error={error} />
                </Modal>
              )}
            </>
          )}
        </main>
      </div>
      {notice && (
        <div role="status" className="toast">
          {notice}
          <button
            className="flat"
            onClick={() => notify("")}
            aria-label={t("Close")}
          >
            <X />
          </button>
        </div>
      )}
    </div>
  );
}
