import type { Page, Panel } from "./navigation";
import { useQuery, type QueryFunctionContext } from "@tanstack/react-query";
import { call, faultInfo, type CommandArgs, type Snapshot } from "./api";
import { pageSize } from "./Pagination";

const size = 100;
function invalid(): never {
  throw new Error("Invalid workspace page");
}

// Only merge the engine's designated collections. Never recursively merge
// user-controlled keys or let "__proto__" alter an object's prototype.
function merge(target: Snapshot, part: Snapshot) {
  for (const field of [
    "tasks",
    "agents",
    "runs",
    "schedules",
    "skills",
    "skillChecks",
    "attempts",
    "notes",
    "messages",
  ] as const) {
    const list: unknown[] = target[field];
    list.push(...part[field]);
  }
  target.engineering.tickets.push(...part.engineering.tickets);
  target.board.flows.push(...part.board.flows);
  target.board.posts.push(...part.board.posts);
  target.policy.restrictions.push(...part.policy.restrictions);
  for (const field of [
    "grants",
    "review_dates",
    "retention",
    "note_versions",
    "toolReceipts",
    "localGrants",
    "connections",
    "transmissions",
    "reviewedSkills",
    "snapshotPins",
    "skillBindings",
    "manifests",
  ] as const) {
    append(target[field], part[field]);
  }
  if ("roles" in part.spend) {
    if (!("roles" in target.spend)) invalid();
    append(target.spend.roles, part.spend.roles);
  }
}
function append(target: object, part: object) {
  for (const key of Object.keys(part)) {
    if (Object.hasOwn(target, key)) invalid();
  }
  Object.defineProperties(target, Object.getOwnPropertyDescriptors(part));
}

export async function readWorkspace(
  workspace: string,
  signal: AbortSignal,
  previous?: Snapshot,
): Promise<Snapshot> {
  signal.throwIfAborted();
  const known =
    previous?.page?.workspace === workspace ? previous.page.token : undefined;
  const first = await call(workspace, "state", {
    page_size: String(size),
    ...(known ? { known } : {}),
  });
  signal.throwIfAborted();
  const meta = first.page;
  // A complete response has no continuation metadata.
  if (!meta) return first;
  if (
    meta.workspace !== workspace ||
    first.board.workspace !== workspace ||
    meta.size !== size ||
    meta.index !== 0 ||
    !Number.isSafeInteger(meta.count) ||
    meta.count < 1 ||
    !/^\d+$/.test(meta.version) ||
    Boolean(meta.next) !== meta.count > 1
  )
    invalid();
  if (
    meta.unchanged &&
    known &&
    known === meta.token &&
    previous?.page?.workspace === workspace &&
    previous.page.version === meta.version &&
    previous.page.next === meta.next &&
    previous.page.count === meta.count
  ) {
    // Retention is time-dependent even when the workspace has no writes.
    return { ...previous, events: first.events };
  }
  if (meta.unchanged || !meta.token) invalid();
  let cursor = meta.next;
  for (let index = 1; index < meta.count; index++) {
    if (!cursor) invalid();
    const part = await call(workspace, "state", {
      page_size: String(size),
      cursor,
    });
    signal.throwIfAborted();
    const page = part.page;
    if (
      !page ||
      page.unchanged ||
      page.token !== meta.token ||
      page.workspace !== workspace ||
      part.board.workspace !== workspace ||
      page.version !== meta.version ||
      page.index !== index ||
      page.count !== meta.count ||
      page.size !== size ||
      Boolean(page.next) !== index + 1 < meta.count
    )
      invalid();
    merge(first, part);
    cursor = page.next;
  }
  return first;
}

// Keep a logical window private until every transport part is checked.
export async function readWindow(
  workspace: string,
  args: CommandArgs<"state">,
  signal: AbortSignal,
  collectUnread?: string[],
) {
  signal.throwIfAborted();
  const first = await call(workspace, "state", args);
  signal.throwIfAborted();
  const meta = first.window;
  const dashboard =
    args.view === "dashboard" || args.view === "dashboard_alerts";
  if (!meta) {
    if (!dashboard || args.known || first.page) invalid();
    return first;
  }
  if (
    first.board.workspace !== workspace ||
    meta.scope !== args.view ||
    !meta.token ||
    first.page ||
    (collectUnread
      ? args.view !== "overview" || !!args.known || meta.unchanged
      : !dashboard && (meta.token !== args.known || meta.unchanged)) ||
    (meta.unchanged && !!meta.more)
  )
    invalid();
  // On alert overflow discard excess bodies before merging each transport
  // part so even the fallback only retains one preview and the unread IDs.
  function collect(part: Snapshot) {
    if (!collectUnread) return;
    const keep = collectUnread.length === 0;
    for (const message of part.messages) {
      if (message.ack) invalid();
      collectUnread.push(message.id);
    }
    part.messages = keep ? part.messages.slice(0, 1) : [];
  }
  collect(first);
  const seen = new Set<string>();
  let more = meta.more;
  while (more !== undefined) {
    if (!more || seen.has(more)) invalid();
    seen.add(more);
    const part = await call(workspace, "state", {
      ...args,
      known: meta.token,
      part: more,
    });
    signal.throwIfAborted();
    const next = part.window;
    if (
      !next ||
      next.token !== meta.token ||
      next.scope !== meta.scope ||
      next.offset !== meta.offset ||
      next.total !== meta.total ||
      next.unread !== meta.unread ||
      next.unread_ids !== undefined ||
      next.unchanged ||
      part.board.workspace !== workspace ||
      part.page
    )
      invalid();
    collect(part);
    merge(first, part);
    for (const id of next.blocked) meta.blocked.push(id);
    for (const id of next.failures) meta.failures.push(id);
    more = next.more;
  }
  delete meta.more;
  return first;
}

export async function readOverview(
  workspace: string,
  signal: AbortSignal,
  previous?: Snapshot,
  alerts = false,
) {
  const view = alerts ? "dashboard_alerts" : "dashboard";
  const known =
    previous?.board.workspace === workspace && previous.window?.scope === view
      ? previous.window.token
      : undefined;
  const data = await readWindow(
    workspace,
    { view, ...(known ? { known } : {}) },
    signal,
  ).catch(async (error: unknown) => {
    if (!alerts || faultInfo(error)?.code !== "limit_exceeded") throw error;
    // The full ID list can exceed a single reply. Start a fresh, versioned
    // multipart overview and publish its compact equivalent only on success.
    const ids: string[] = [];
    const result = await readWindow(workspace, { view: "overview" }, signal, ids);
    const meta = result.window;
    if (!meta || meta.total < ids.length) invalid();
    meta.scope = view;
    meta.unread = ids.length;
    meta.unread_ids = ids;
    meta.total -= ids.length - result.messages.length;
    return result;
  });
  signal.throwIfAborted();
  const meta = data.window;
  if (!meta) return data;
  const { unread, unread_ids: ids } = meta;
  if (unread === undefined || !Number.isSafeInteger(unread) || unread < 0)
    invalid();
  if (meta.unchanged) {
    if (
      !previous ||
      known !== meta.token ||
      previous.window?.unread !== unread ||
      ids !== undefined ||
      data.messages.length
    )
      invalid();
    return { ...previous, events: data.events };
  }
  // Today needs one preview. Only opted-in desktop notifications need the
  // identity of every unread message, even when the total has not changed.
  if (
    data.messages.length !== Math.min(unread, 1) ||
    data.messages[0]?.ack ||
    (alerts
      ? !Array.isArray(ids) ||
        ids.length !== unread ||
        ids[0] !== data.messages[0]?.id ||
        new Set(ids).size !== unread
      : ids !== undefined)
  )
    invalid();
  return data;
}
export function useWorkspace(workspace: string, alerts: boolean) {
  return useQuery<Snapshot>({
    queryKey: [workspace, "state", { alerts }],
    gcTime: 0,
    // Keep Settings mounted while establishing a new notification baseline.
    placeholderData: (previous, last) =>
      last?.queryKey[0] === workspace ? previous : undefined,
    queryFn: ({ signal, client, queryKey }) =>
      readOverview(workspace, signal, client.getQueryData<Snapshot>(queryKey), alerts),
    retry: (count, error) =>
      count === 0 && faultInfo(error)?.code === "refresh_required",
    retryDelay: 100,
    refetchInterval: 3000,
    refetchIntervalInBackground: alerts,
  });
}

function delay(signal: AbortSignal) {
  return new Promise<void>((resolve, reject) => {
    const cancel = () => {
      clearTimeout(timer);
      reject(signal.reason);
    };
    const timer = setTimeout(() => {
      signal.removeEventListener("abort", cancel);
      resolve();
    }, 150);
    signal.addEventListener("abort", cancel, { once: true });
  });
}
// A worker can commit between the overview and any subsequent window.
// Refresh the active overview once. Its new key will start a clean read.
// Never merge generations or repeat a command that might have written data.
async function readCurrentWindow(
  { client, queryKey, signal }: QueryFunctionContext,
  workspace: string,
  args: CommandArgs<"state">,
) {
  try {
    return await readWindow(workspace, args, signal);
  } catch (error) {
    signal.throwIfAborted();
    if (faultInfo(error)?.code !== "refresh_required") throw error;
    const overview = { queryKey: [workspace, "state"], type: "active" } as const;
    const current = () =>
      client.getQueriesData<Snapshot>(overview)[0]?.[1]?.window?.token;
    if (current() === args.known) {
      // Coalesce bursts of changes and join any active overview request.
      await delay(signal);
      signal.throwIfAborted();
      if (current() === args.known)
        await client.refetchQueries(
          overview,
          { cancelRefetch: false },
        );
    }
    signal.throwIfAborted();
    // Pinned editors cannot follow a new token. Cancelling their original
    // query would leave an empty panel in the loading state indefinitely.
    if (
      args.view !== "run" &&
      args.view !== "note" &&
      current() &&
      current() !== args.known
    )
      await client.cancelQueries({ queryKey, exact: true });
    throw error;
  }
}

export type RowScope = "search" | "work" | "activity" | "memory" | "handoffs";

export function useWindowRows(
  workspace: string,
  token: string | undefined,
  scope: RowScope | undefined,
  term: string,
  offset: number,
) {
  return useQuery({
    queryKey: [workspace, "window", token, scope, term, offset],
    enabled: Boolean(token && scope),
    gcTime: 0,
    staleTime: Infinity,
    retry: false,
    queryFn: async (context) => {
      const { signal } = context;
      if (!token || !scope) invalid();
      signal.throwIfAborted();
      if (term) await delay(signal);
      signal.throwIfAborted();
      const data = await readCurrentWindow(
        context,
        workspace,
        {
          view: scope,
          known: token,
          query: term,
          offset: String(offset),
        },
      );
      signal.throwIfAborted();
      const meta = data.window;
      if (
        !meta ||
        meta.scope !== scope ||
        meta.token !== token ||
        meta.unchanged ||
        data.board.workspace !== workspace ||
        !Number.isSafeInteger(meta.total) ||
        meta.total < 0 ||
        meta.offset !==
          (offset < meta.total
            ? offset
            : Math.max(0, Math.ceil(meta.total / pageSize) - 1) * pageSize) ||
        (scope === "handoffs" &&
          data.messages.length !== Math.min(pageSize, meta.total - meta.offset))
      )
        invalid();
      return data;
    },
  });
}

const sections: Partial<{ [P in Page]: Lowercase<P> }> = {
  Skills: "skills",
  Workflows: "workflows",
  Outbox: "outbox",
  Settings: "settings",
};

// Keep the previous complete section mounted during same-workspace refreshes.
// In Settings this preserves unsaved forms and keeps the MCP event paired with
// the same generation of permissions and task details.
export function useSection(
  workspace: string,
  overview: Snapshot | undefined,
  page: Page,
  query: string,
) {
  const token = overview?.window?.token;
  const scope = token && !query ? sections[page] : undefined;
  const source = useQuery<Snapshot>({
    queryKey: [workspace, "collection", scope, token],
    placeholderData: (previous, last) =>
      scope && last?.queryKey[0] === workspace && last.queryKey[2] === scope
        ? previous
        : undefined,
    enabled: !!(token && scope),
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    queryFn: (context) => {
      if (!scope || !token) invalid();
      return readCurrentWindow(context, workspace, { view: scope, known: token });
    },
  });
  return { source, pageData: scope ? source.data : overview };
}

// Keep full reads opt-in for views that need cross-collection joins.
export function useExpanded(
  workspace: string,
  token: string | undefined,
  enabled: boolean,
) {
  return useQuery<Snapshot>({
    queryKey: [workspace, "expanded", token],
    placeholderData: (previous, last) =>
      enabled && last?.queryKey[0] === workspace ? previous : undefined,
    enabled: enabled && !!token,
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    queryFn: async ({ signal }) => {
      const data = await readWorkspace(workspace, signal);
      if (data.page?.token !== token) invalid();
      return data;
    },
  });
}

export function useRecord(
  workspace: string,
  token: string | undefined,
  panel: Panel | { kind: "run"; record: { id: string } } | undefined,
) {
  const views: Partial<Record<Panel["kind"], string>> = {
    work: "task",
    run: "run",
    note: "note",
    agent: "roster",
    schedule: "schedule_options",
  };
  const view = panel && views[panel.kind];
  // Duplicating a member starts a new record with no existing assignments.
  const record =
    panel && "record" in panel && view !== "schedule_options"
      ? panel.record?.id || undefined
      : undefined;
  const ready = !!(token && view &&
    (record || view === "roster" || view === "schedule_options"));
  return useQuery<Snapshot>({
    queryKey: [workspace, "detail", token, view, record],
    placeholderData: (previous, last) =>
      (view === "run" || view === "task") &&
      last?.queryKey[0] === workspace &&
      last.queryKey[3] === view &&
      last.queryKey[4] === record
        ? previous
        : undefined,
    enabled: ready,
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    queryFn: async (context) => {
      const { signal } = context;
      if (!ready || !token || !view) invalid();
      const data = await readCurrentWindow(context, workspace, {
        view, known: token, ...(record && { record }),
      });
      signal.throwIfAborted();
      if (
        data.window?.token !== token ||
        data.window.scope !== view ||
        (view === "roster" &&
          ((record && !data.agents.some((a) => a.id === record)) ||
            data.runs.length > 1 ||
            data.runs.some((run) => !record || run.agent !== record) ||
            data.tasks.some((task) => !record || task.owner !== record) ||
            Object.keys(data.grants ?? {}).some((id) => id !== record))) ||
        (view === "task" &&
          (data.tasks.length !== 1 || data.tasks[0].id !== record)) ||
        (view === "run" &&
          (data.runs.length !== 1 ||
            data.runs[0].id !== record ||
            data.attempts.some((attempt) => attempt.run !== record))) ||
        data.board.workspace !== workspace
      )
        invalid();
      return data;
    },
  });
}
