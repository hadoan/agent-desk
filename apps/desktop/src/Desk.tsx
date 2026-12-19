import { reviewGates } from "./gates";
import {
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type ComponentProps,
} from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  Bot,
  BookOpen,
  CalendarClock,
  ClipboardCheck,
  Globe,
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
  Target,
  Workflow,
  X,
  type LucideIcon,
} from "lucide-react";
import { useWorkspace, useExpanded, useRecord, useSection } from "./workspace";
import { call, type Command, type Snapshot } from "./api";
import { Alert, Avatar, Brand, Modal } from "./ui";
import { Locale, useText } from "./i18n";
import { Pages } from "./Pages";
import { Editor } from "./Editor";
import { DesktopAlerts, useDesktopAlerts } from "./Preferences";
import type { Page, Panel } from "./navigation";

const navigation: [string, [Page, LucideIcon][]][] = [
  [
    "Overview",
    [
      ["Today", Sun],
      ["Objectives", Target],
      ["Work", FolderKanban],
      ["Inbox", Inbox],
      ["Handoffs", ClipboardCheck],
      ["Browser", Globe],
      ["Outbox", Send],
    ],
  ],
  [
    "Team",
    [
      ["Live team", Activity],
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
  Handoffs: ["New handoff", { kind: "handoff" }],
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
  const language = useContext(Locale);
  const [clock, resetClock] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => resetClock(new Date()), 30000);
    const refresh = () => resetClock(new Date());
    window.addEventListener("focus", refresh);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", refresh);
    };
  }, []);
  const state = useWorkspace(workspace, useDesktopAlerts());
  const client = useQueryClient();
  const [page, go] = useState<Page>("Today");
  const [receipt, setReceipt] = useState("");
  const [focus, setFocus] = useState("");
  const [panel, set] = useState<Panel>();
  const [error, fail] = useState<unknown>();
  const [busy, wait] = useState(false);
  const [query, filter] = useState("");
  const [menu, toggle] = useState(false);
  const [notice, notify] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const menuButton = useRef<HTMLButtonElement>(null);
  const rail = useRef<HTMLElement>(null);
  const main = useRef<HTMLElement>(null);
  const returnTo = useRef<{ page: Page; target: Element | null } | null>(null);
  useLayoutEffect(() => {
    // Preserve the original launcher through a sequence of replacement panels.
    // A completed action may remove its row or navigate to another page.
    if (panel || !returnTo.current) return;
    const origin = returnTo.current;
    returnTo.current = null;
    if (
      origin.page === page &&
      origin.target instanceof HTMLElement &&
      origin.target !== document.body &&
      origin.target.isConnected
    ) {
      origin.target.focus();
      if (document.activeElement === origin.target) return;
    }
    main.current?.focus({ preventScroll: true });
  }, [page, panel]);
  function closeMenu() {
    toggle(false);
    requestAnimationFrame(() => menuButton.current?.focus());
  }
  useEffect(() => {
    if (!menu) return;
    rail.current?.querySelector("select")?.focus();
    const media = window.matchMedia?.("(max-width: 860px)");
    const onResize = () => {
      if (!media?.matches) toggle(false);
    };
    media?.addEventListener("change", onResize);
    return () => media?.removeEventListener("change", onResize);
  }, [menu]);
  useEffect(() => {
    if (content.current) content.current.scrollTop = 0;
  }, [page, workspace, focus]);
  useEffect(() => {
    const handle = (e: KeyboardEvent) => {
      if (panel || busy || e.defaultPrevented || e.isComposing) return;
      if (menu && e.key === "Escape") {
        e.preventDefault();
        closeMenu();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        toggle(false);
        const focus = () => {
          search.current?.focus();
          search.current?.select();
        };
        if (menu) requestAnimationFrame(focus);
        else focus();
      }
      if (
        e.altKey &&
        !e.ctrlKey &&
        !e.shiftKey &&
        ["1", "2", "3"].includes(e.key)
      ) {
        e.preventDefault();
        navigate((["Today", "Work", "Inbox"] as const)[Number(e.key) - 1]);
      }
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, [panel, menu, busy]);
  useEffect(() => {
    if (!notice) return;
    const id = setTimeout(() => notify(""), 3200);
    return () => clearTimeout(id);
  }, [notice]);
  function open(p?: Panel) {
    if (!busy) {
      if (p && !panel)
        returnTo.current = { page, target: document.activeElement };
      fail(undefined);
      set(p);
    }
  }
  function navigate(p: Page, id = "", receiptId = "") {
    setReceipt(receiptId);
    setFocus(id);
    go(p);
    toggle(false);
    filter("");
    open();
    requestAnimationFrame(() => main.current?.focus({ preventScroll: true }));
  }
  async function save(...command: Command) {
    const [action] = command;
    if (busy) return;
    const origin = { page, target: document.activeElement };
    wait(true);
    fail(undefined);
    try {
      const result = await call(workspace, ...command);
      // Derived views change keys as soon as the overview generation advances.
      // Refetching them with the old token would race every write.
      await client.invalidateQueries({
        queryKey: [workspace],
        predicate: ({ queryKey }) =>
          !["window", "expanded", "detail", "collection"].includes(
            String(queryKey[1]),
          ),
      });
      if (
        [
          "inspect",
          "identify-cli",
          "backup",
          "doctor",
          "post_report",
          "schedule-preview",
          "export-template",
          "export-memory",
          "memory-file",
          "activity-export",
          "note-remove",
          "export-skill",
          "archive-skill",
          "discover",
          "note-history",
          "skill-test",
        ].includes(action)
      ) {
        if (!panel) returnTo.current = origin;
        set({ kind: "response", value: result });
      } else {
        set(undefined);
        if (action === "handoffs-create") {
          setFocus("");
          go("Handoffs");
          filter("");
        }
        if (action === "start") {
          go("Activity");
          filter("");
        }
        if (command[0] === "start" && command[1].runtime === "codex") {
          // Use the freshly loaded dashboard record to open the existing
          // detail query. Never manufacture a draft or send during navigation.
          const current = client.getQueriesData<Snapshot>({
            queryKey: [workspace, "state"],
            type: "active",
          })[0]?.[1];
          const run = current?.runs.find(
            (r) =>
              typeof result === "object" &&
              result &&
              "id" in result &&
              r.id === result.id &&
              r.runtime === "codex" &&
              r.status === "manual",
          );
          if (run) set({ kind: "run", record: run });
          else
            notify(
              typeof result === "object" && result && "approval" in result
                ? "Request sent. The draft will appear in Activity."
                : "Open the run in Activity to review the Codex request.",
            );
        } else notify("Saved");
      }
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  const s = state.data;
  const { source, pageData } = useSection(workspace, s, page, query);
  const brief = useQuery({
    queryKey: [workspace, "brief", s?.window?.token],
    queryFn: () => call(workspace, "brief", {}),
    enabled: !!s,
    retry: false,
    gcTime: 0,
    refetchInterval: s?.window?.token ? 30000 : 5000,
    placeholderData: (previous, last) =>
      last?.queryKey[0] === workspace ? previous : undefined,
  });
  const pending = s
    ? (brief.data?.actions?.length ?? 0) +
      (s.window?.unread ?? s.messages.filter((m) => !m.ack).length) +
      s.board.posts.filter((p) => p.status === "pending").length +
      s.board.flows.filter((f) => reviewGates(f).length > 0).length +
      s.runs.filter((r) => r.decision === "pending" || r.status === "manual")
        .length
    : 0;
  const add = create[page];
  const nav = (item: Page, Icon: LucideIcon) => (
    <button
      key={item}
      aria-keyshortcuts={
        item === "Today"
          ? "Alt+1"
          : item === "Work"
            ? "Alt+2"
            : item === "Inbox"
              ? "Alt+3"
              : undefined
      }
      aria-label={
        item === "Inbox" && pending ? t(item) + " " + pending : undefined
      }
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
      {s && <DesktopAlerts s={s} />}
      <button
        className="skip"
        onClick={() => {
          toggle(false);
          requestAnimationFrame(() => main.current?.focus());
        }}
      >
        {t("Skip to content")}
      </button>
      <aside ref={rail} id="rail" data-open={menu}>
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
        <nav aria-label={t("Workspace navigation")}>
          {navigation.map(([heading, items]) => (
            <div key={heading}>
              <h3>{t(heading)}</h3>
              {items.map(([name, Icon]) => nav(name, Icon))}
            </div>
          ))}
        </nav>
        <footer>
          {nav("Settings", Settings)}
          <button onClick={() => void call(workspace, "quit", {}).catch(fail)}>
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
        <button className="shade" aria-label={t("Close")} onClick={closeMenu} />
      )}
      <div className="content" ref={content} inert={menu}>
        <div className="bar">
          <button
            ref={menuButton}
            aria-controls="rail"
            aria-expanded={menu}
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
              aria-keyshortcuts="Control+k"
              type="search"
              aria-label={t("Search workspace")}
              placeholder={t("Search workspace")}
              value={query}
              onChange={(e) => filter(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") filter("");
              }}
            />
            <kbd>{t("Ctrl K")}</kbd>
          </label>
          {picker}
          <button
            className="flat"
            onClick={() => {
              void state.refetch();
              void brief.refetch();
              void client.invalidateQueries({ queryKey: ["", "workspaces"] });
            }}
            aria-label={t("Retry")}
          >
            <RefreshCw />
          </button>
          {s && (
            <button
              disabled={busy}
              onClick={() =>
                s.paused ? save("resume", {}) : save("pause-all", {})
              }
            >
              {s.paused ? <Play /> : <Pause />}
              {t(s.paused ? "Resume" : "Pause all")}
            </button>
          )}
        </div>
        <main tabIndex={-1} ref={main} aria-busy={state.isPending}>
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
                  <h1 aria-live="polite">
                    {query
                      ? t("Search workspace")
                      : page === "Live team" && focus
                        ? t("Agent home")
                        : t(page)}
                  </h1>
                  {page === "Today" && !query && (
                    <small>
                      {clock.toLocaleString(language, {
                        weekday: "long",
                        month: "long",
                        day: "numeric",
                        hour: "2-digit",
                        minute: "2-digit",
                      })}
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
              {pageData ? (
                <Pages
                  key={query ? "search" : page}
                  {...{ workspace, page, query, open, save }}
                  s={pageData}
                  go={navigate}
                  receipt={receipt}
                  focus={focus}
                  live={brief.data}
                  liveError={brief.error}
                />
              ) : source.isError ? (
                <>
                  <Alert error={source.error} />
                  <button
                    onClick={async () => {
                      const refreshed = await state.refetch();
                      if (refreshed.data?.window?.token === s.window?.token)
                        await source.refetch();
                    }}
                  >
                    {t("Retry")}
                  </button>
                </>
              ) : (
                <p role="status">{t("Loading…")}</p>
              )}
              {panel && (
                <Modal
                  busy={busy}
                  focusField={
                    panel.kind === "task" ||
                    panel.kind === "handoff" ||
                    panel.kind === "agent" ||
                    panel.kind === "schedule" ||
                    panel.kind === "note" ||
                    ((panel.kind === "flow" ||
                      panel.kind === "post" ||
                      panel.kind === "skill") &&
                      !panel.record)
                  }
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
                        handoff: "New handoff",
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
                  <Alert error={error} focus />
                  <fieldset disabled={busy} aria-busy={busy}>
                    <PanelEditor {...{ workspace, s, panel, save, open }} />
                  </fieldset>
                </Modal>
              )}
            </>
          )}
        </main>
      </div>
      {notice && (
        <div role="status" className="toast">
          {t(notice)}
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

const activeRun = (status: string) =>
  ["queued", "running", "supervising", "retry_wait"].includes(status);

// Pin editable records to their evidence. A live run starts following the
// overview but must stop as soon as its result becomes reviewable.
function PanelEditor(props: ComponentProps<typeof Editor>) {
  const t = useText();
  const { workspace, panel, s } = props;
  const [pinned, pin] = useState(() =>
    panel.kind === "work" ||
    (panel.kind === "run" && activeRun(panel.record.status))
      ? undefined
      : s.window?.token,
  );
  const token = pinned ?? s.window?.token;
  const detail =
    !!token &&
    (panel.kind === "run" ||
      panel.kind === "work" ||
      panel.kind === "agent" ||
      panel.kind === "schedule" ||
      (panel.kind === "note" && !!panel.record));
  const full =
    !!token &&
    !detail &&
    ![
      "task",
      "event",
      "emergency",
      "response",
      "note",
      "post",
      "handoff",
    ].includes(panel.kind);
  const record = useRecord(workspace, token, panel);
  const run = panel.kind === "run" ? record.data?.runs[0] : undefined;
  useLayoutEffect(() => {
    if (run && !pinned && !record.isPlaceholderData && !activeRun(run.status))
      pin(token);
  }, [run, pinned, record.isPlaceholderData, token]);
  const expanded = useExpanded(workspace, full ? token : undefined, full);
  const source = detail ? record : full ? expanded : undefined;
  if (source && !source.data)
    return source.isError ? (
      <Alert error={source.error} />
    ) : (
      <p role="status" data-editor-loading>
        {t("Loading…")}
      </p>
    );
  if ((panel.kind === "work" || run) && record.data) {
    return (
      <fieldset
        disabled={record.isPlaceholderData}
        aria-busy={record.isPlaceholderData}
      >
        <Editor
          {...props}
          panel={
            run
              ? { kind: "run", record: run }
              : { kind: "work", record: record.data.tasks[0] }
          }
          s={record.data}
        />
      </fieldset>
    );
  }
  if (panel.kind === "agent" && panel.record?.id) {
    // Roster choices contain IDs only. Compare the pinned member with
    // the live dashboard before an old editor can overwrite a runtime switch.
    const live = s.agents.find((a) => a.id === panel.record?.id);
    if (live?.runtime && live.runtime !== panel.record.runtime)
      return (
        <p role="alert">
          {t("This agent’s runtime changed. Reopen the agent before editing.")}
        </p>
      );
  }
  return <Editor {...props} s={source?.data ?? s} />;
}
