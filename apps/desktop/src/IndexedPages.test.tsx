import {
  act,
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { Snapshot } from "./api";
import { Pages } from "./Pages";
import type { Page } from "./navigation";
import {
  agentFixture,
  emptySnapshot,
  manualRun,
  taskFixture,
  faultFixture,
} from "./fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const ipc = vi.mocked(invoke);
const token = "a".repeat(64);
const newer = "b".repeat(64);
beforeAll(() => {
  configure({ asyncUtilTimeout: 8000 });
  document.documentElement.lang = "en";
});
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

function snapshot(
  scope: string,
  total: number,
  offset = 0,
  version = token,
): Snapshot {
  return {
    ...emptySnapshot(),
    window: {
      scope,
      total,
      token: version,
      offset,
      open_tasks: 0,
      unchanged: false,
      blocked: [],
      failures: [],
    },
  };
}
function work(total: number, offset = 0, version = token) {
  const s = snapshot("work", total, offset, version);
  s.tasks = Array.from({ length: Math.min(50, total - offset) }, (_, i) =>
    taskFixture("t" + (offset + i), "Work " + (offset + i), "owner"),
  );
  return s;
}
function expected(view: string, offset = 0, query = "", known = token) {
  return {
    workspace: "sample",
    action: "state",
    args: { view, offset: String(offset), query, known },
  };
}
function setup(initial: Page, query = "", overview = snapshot("overview", 0)) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  const open = vi.fn(),
    save = vi.fn(),
    go = vi.fn();
  const tree = (page: Page, s: Snapshot, query: string) => (
    <QueryClientProvider client={client}>
      <Pages workspace="sample" {...{ page, s, query, open, save, go }} />
    </QueryClientProvider>
  );
  const view = render(tree(initial, overview, query));
  return {
    ...view,
    open,
    save,
    go,
    update: (page: Page, s = overview, term = "") =>
      view.rerender(tree(page, s, term)),
  };
}

it("requests only the selected work window, maintains focus and clamps after a token change", async () => {
  const overview = work(1);
  overview.tasks[0].title = "Overview only";
  ipc
    .mockResolvedValueOnce(work(103))
    .mockResolvedValueOnce(work(103, 50))
    .mockResolvedValueOnce(work(103, 100))
    .mockResolvedValue(work(51, 50, newer));
  const { container, update, open } = setup("Work", "", overview);
  await screen.findByText("Work 0");
  expect(container.querySelectorAll(".row")).toHaveLength(50);
  expect(screen.queryByText("Overview only")).toBeNull();
  expect(ipc).toHaveBeenCalledWith("desk", expected("work"));
  const nav = within(
    screen.getByRole("navigation", { name: "Work · Pagination" }),
  );
  fireEvent.click(nav.getByText("Next page"));
  await screen.findByText("Work 50");
  expect(document.activeElement).toBe(nav.getByRole("status"));
  expect(ipc).toHaveBeenCalledWith("desk", expected("work", 50));
  fireEvent.click(nav.getByText("Next page"));
  await screen.findByText("Work 102");
  expect(container.querySelectorAll(".row")).toHaveLength(3);
  update("Work", snapshot("overview", 0, 0, newer));
  expect(screen.queryByText("Work 102")).toBeNull();
  await screen.findByText("Work 50");
  expect(ipc).toHaveBeenCalledWith("desk", expected("work", 100, "", newer));
  expect(ipc).toHaveBeenCalledWith("desk", expected("work", 50, "", newer));
  expect(nav.getByRole("status").textContent).toContain("Page 2 of 2");
  fireEvent.click(screen.getByText("Work 50"));
  expect(open).toHaveBeenCalledWith({
    kind: "work",
    record: work(51, 50, newer).tasks[0],
  });
});

it("sends the filter verbatim, resets the board and ignores a late page result", async () => {
  let release: (value: Snapshot) => void;
  const pending = new Promise<Snapshot>((resolve) => {
    release = resolve;
  });
  ipc
    .mockResolvedValueOnce(work(51))
    .mockResolvedValueOnce(work(51, 50))
    .mockReturnValueOnce(pending)
    .mockResolvedValue(work(1));
  const { container } = setup("Work");
  fireEvent.click(await screen.findByText("Next page"));
  await screen.findByText("Work 50");
  fireEvent.click(screen.getByText("Board"));
  await waitFor(() =>
    expect(ipc).toHaveBeenNthCalledWith(3, "desk", expected("work")),
  );
  const term = "  Straße  ";
  fireEvent.change(screen.getByLabelText("Filter"), {
    target: { value: term },
  });
  await screen.findByText("Work 0");
  expect(ipc).toHaveBeenLastCalledWith("desk", expected("work", 0, term));
  await act(async () => {
    release(work(50));
    await pending;
  });
  expect(container.querySelectorAll(".kanban .row")).toHaveLength(1);
  expect(screen.queryByText("Work 49")).toBeNull();
});

it("retains indexed activity order, historical transmissions and attempt charges, then shows ordered notes", async () => {
  const activity = snapshot("activity", 2);
  activity.runs = ["newest", "older"].map((id) => ({
    ...manualRun("owner"),
    id,
    task: id,
  }));
  activity.attempts = [
    {
      run: "newest",
      number: 1,
      started: 1,
      ended: 2,
      outcome: "succeeded",
      runtime: "provider",
      cost: "0.44",
      tokens: 1,
      skill_digest: "",
    },
  ];
  activity.transmissions.older = {
    provider: "wasm-v1",
    model: "model",
    scheduled: false,
    at: 1,
    destination: "local",
    fingerprint: "abc",
    outcome: "draft",
  };
  const memory = snapshot("memory", 2);
  memory.notes = ["Pinned", "Other"].map((text) => ({
    id: text,
    text,
    source: "owner",
    scope: "private",
    confidence: "high",
    pinned: text === "Pinned",
    status: "active",
  }));
  ipc.mockResolvedValueOnce(activity).mockResolvedValueOnce(memory);
  const { container, update } = setup("Activity");
  await screen.findByText(/Recorded cost · 0.44/);
  const output = () =>
    Array.from(container.querySelectorAll(".row"), (el) => el.textContent);
  expect(output()[0]).toContain("newest");
  expect(output()[1]).toContain("No provider fee");
  update("Memory");
  await screen.findByText(/★ Pinned/);
  expect(output()[0]).toContain("Pinned");
  expect(output()[1]).toContain("Other");
  expect(ipc).toHaveBeenCalledWith("desk", expected("memory"));
});

it("renders each server search hit once in section order without client text matching", async () => {
  const search = snapshot("search", 10);
  search.agents = [agentFixture("editor")];
  search.tasks = [taskFixture("work", "Task title", "editor")];
  search.messages = [
    {
      id: "message",
      text: "Message body",
      task: "work",
      agent: "editor",
      due: "",
      ack: false,
    },
  ];
  search.runs = [{ ...manualRun("editor"), task: "Review this" }];
  search.skills = ["new", "old"].map((digest, i) => ({
    digest,
    id: "skill",
    name: "Edition " + digest,
    path: "",
    description: "",
    text: "",
    reviewed: i === 0,
  }));
  search.snapshotPins.skill = "new";
  search.reviewedSkills.skill = ["old"];
  search.notes = [
    {
      id: "memo",
      text: "Important",
      scope: "private",
      source: "owner",
      confidence: "high",
      pinned: false,
      status: "active",
    },
  ];
  search.schedules = [
    {
      id: "daily",
      agent: "editor",
      task: "work",
      zone: "UTC",
      time: "08:00",
      enabled: false,
      rule: "daily",
      revision: 1,
    },
  ];
  search.board.flows = [
    {
      id: "flow",
      name: "My flow",
      revision: 1,
      steps: [],
      status: "active",
      blocked: "",
    },
  ];
  search.board.posts = [
    {
      id: "post",
      title: "Draft",
      copy: "",
      status: "pending",
      revision: 1,
      destination: "Local",
      evidence: "",
      live: "",
      receipt: "",
      fingerprint: "",
      expires: 0,
      measurements: [],
      team: null,
      qualified: null,
      submitted: null,
      decided: null,
      delivered: null,
      prepared_minutes: null,
      review_minutes: null,
      corrections: null,
      history: [],
      revisions: [],
    },
  ];
  ipc
    .mockResolvedValueOnce(search)
    .mockResolvedValueOnce(snapshot("search", 0));
  const { update, save } = setup("Today", "unshown index term");
  await screen.findByText("Task title");
  expect(screen.getAllByRole("heading").map((h) => h.textContent)).toEqual([
    "Organization",
    "Work",
    "Inbox",
    "Activity",
    "Skills",
    "Memory",
    "Schedules",
    "Workflows",
    "Outbox",
  ]);
  expect(screen.getAllByText(/Review this/)).toHaveLength(1);
  expect(screen.getAllByText("Draft")).toHaveLength(1);
  expect(screen.getByText("Offline snapshot")).toBeTruthy();
  expect(screen.getByText("Previously approved")).toBeTruthy();
  expect(screen.getAllByText(/Edition /)[0].textContent).toContain(
    "Edition new",
  );
  fireEvent.click(screen.getByText("Acknowledge"));
  expect(save).toHaveBeenCalledWith("ack", { id: "message" });
  update("Today", undefined, "another query");
  await screen.findByText("No results");
  expect(ipc).toHaveBeenLastCalledWith(
    "desk",
    expected("search", 0, "another query"),
  );
  expect(screen.queryByText("Task title")).toBeNull();
});

it("keeps activity history on its cursor query and cancels pending run rows when switching modes", async () => {
  let release: (value: Snapshot) => void;
  const pending = new Promise<Snapshot>((resolve) => {
    release = resolve;
  });
  const activity = snapshot("activity", 1);
  activity.runs = [manualRun("late")];
  ipc.mockReturnValueOnce(pending).mockImplementation(async (_cmd, payload) => {
    if (payload && "action" in payload && payload.action === "history")
      return [
        {
          id: "event",
          at: 1,
          actor: "owner",
          action: "History evidence",
          version: "1",
        },
      ];
    if (
      payload &&
      "action" in payload &&
      payload.action === "activity-settings"
    )
      return { days: 30, entries: 100, cleared_through: "0", version: "1" };
    throw Error("Unexpected request");
  });
  setup("Activity");
  await waitFor(() =>
    expect(ipc).toHaveBeenCalledWith("desk", expected("activity")),
  );
  fireEvent.click(screen.getByText("History"));
  await screen.findByText("History evidence");
  await act(async () => {
    release(activity);
    await pending;
  });
  fireEvent.change(screen.getByLabelText("Filter"), {
    target: { value: "evidence" },
  });
  expect(screen.getByText("History evidence")).toBeTruthy();
  expect(screen.queryByText(/T · late/)).toBeNull();
  expect(ipc).toHaveBeenCalledTimes(3);
});

it("debounces rapid search changes and reads only the final indexed query", async () => {
  const result = snapshot("search", 1);
  result.tasks = [taskFixture("t1", "Indexed result", "owner")];
  ipc.mockResolvedValue(result);
  const { update } = setup("Today", "first");
  update("Today", undefined, "second");
  update("Today", undefined, "third");
  await screen.findByText("Indexed result");
  expect(ipc).toHaveBeenCalledExactlyOnceWith(
    "desk",
    expected("search", 0, "third"),
  );
});

it("uses the overview open count, including zero, and exposes a retry without displaying cached rows", async () => {
  const overview = snapshot("overview", 0);
  overview.window!.open_tasks = 210;
  const { update } = setup("Today", "", overview);
  expect(screen.getByText("210")).toBeTruthy();
  const zero = snapshot("overview", 0);
  zero.tasks = [taskFixture("work", "Unrelated sample", "owner")];
  update("Today", zero);
  expect(screen.getByRole("button", { name: "Open tasks 0" })).toBeTruthy();
  expect(ipc).not.toHaveBeenCalled();
  ipc
    .mockRejectedValueOnce(faultFixture("storage"))
    .mockResolvedValueOnce(work(1));
  update("Work", zero);
  await screen.findByRole("alert");
  expect(screen.queryByText("Unrelated sample")).toBeNull();
  fireEvent.click(screen.getByText("Retry"));
  await screen.findByText("Work 0");
});
