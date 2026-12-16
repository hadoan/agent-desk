import type { Panel } from "./navigation";
import { useQuery } from "@tanstack/react-query";
import { call, faultInfo, type Snapshot } from "./api";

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

export async function readOverview(
  workspace: string,
  signal: AbortSignal,
  previous?: Snapshot,
) {
  const known = previous?.window?.token;
  const data = await call(workspace, "state", {
    view: "overview",
    ...(known ? { known } : {}),
  });
  signal.throwIfAborted();
  const meta = data.window;
  if (!meta) {
    if (data.page || known) invalid();
    return data;
  }
  if (
    meta.scope !== "overview" ||
    data.board.workspace !== workspace ||
    !meta.token
  )
    invalid();
  if (!meta.unchanged) return data;
  if (!previous || known !== meta.token) invalid();
  return { ...previous, events: data.events };
}
export function useWorkspace(workspace: string, background: boolean) {
  return useQuery({
    queryKey: [workspace, "state", {}],
    queryFn: ({ signal, client, queryKey }) =>
      readOverview(workspace, signal, client.getQueryData<Snapshot>(queryKey)),
    retry: (count, error) =>
      count === 0 && faultInfo(error)?.code === "refresh_required",
    retryDelay: 100,
    refetchInterval: 3000,
    refetchIntervalInBackground: background,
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
export function useWindowRows(
  workspace: string,
  token: string | undefined,
  scope: "search" | "work" | "activity" | "memory" | undefined,
  term: string,
  offset: number,
) {
  return useQuery({
    queryKey: [workspace, "window", token, scope, term, offset],
    enabled: Boolean(token && scope),
    gcTime: 0,
    staleTime: Infinity,
    retry: false,
    queryFn: async ({ signal }) => {
      if (!token || !scope) invalid();
      signal.throwIfAborted();
      if (term) await delay(signal);
      signal.throwIfAborted();
      const data = await call(workspace, "state", {
        view: scope,
        known: token,
        query: term,
        offset: String(offset),
      });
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
            : Math.max(0, Math.ceil(meta.total / 50) - 1) * 50)
      )
        invalid();
      return data;
    },
  });
}

// Keep full reads opt-in for views that need cross-collection joins.
export function useExpanded(
  workspace: string,
  token: string | undefined,
  enabled: boolean,
) {
  return useQuery({
    queryKey: [workspace, "expanded", token],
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
  panel: Panel | undefined,
) {
  const view =
    panel?.kind === "work"
      ? "task"
      : panel?.kind === "note"
        ? "note"
        : undefined;
  const record = panel && "record" in panel ? panel.record?.id : undefined;
  return useQuery({
    queryKey: [workspace, "detail", token, view, record],
    enabled: !!(token && record && view),
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    queryFn: async ({ signal }) => {
      if (!token || !record || !view) invalid();
      const data = await call(workspace, "state", {
        view,
        known: token,
        record,
      });
      signal.throwIfAborted();
      if (
        data.window?.token !== token ||
        data.window.scope !== view ||
        data.board.workspace !== workspace
      )
        invalid();
      return data;
    },
  });
}
