import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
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
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { Desk } from "./Desk";
import { PreferencesProvider } from "./Preferences";
import {
  agentFixture,
  emptySnapshot,
  faultFixture,
  manualRun,
  taskFixture,
} from "./fixtures";
import type { Snapshot } from "./api";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const ipc = vi.mocked(invoke);
const first = "a".repeat(64),
  second = "b".repeat(64);
beforeAll(() => {
  document.documentElement.lang = "en";
  configure({ asyncUtilTimeout: 8000 });
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
});
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  localStorage.clear();
});

const task = {
  ...taskFixture("calendar", "Review calendar", "editor"),
  dependencies: "already-complete",
};
const blocked = {
  ...taskFixture("blocked", "Waiting for input", "editor"),
  dependencies: "awaiting-review",
};
const completed = {
  ...manualRun("editor"),
  id: "r1",
  status: "succeeded",
  task: task.id,
  text: "Calendar draft",
};
const note = {
  id: "memo",
  text: "Private outline",
  scope: "private",
  source: "owner",
  status: "active",
  pinned: false,
  confidence: "high",
};
function reply(scope: string, token: string, record = ""): Snapshot {
  const s = emptySnapshot();
  s.window = {
    scope,
    token,
    total: 1,
    offset: 0,
    open_tasks: 143,
    unchanged: false,
    blocked: [],
    failures: [],
  };
  if (scope === "dashboard") {
    s.agents = [agentFixture("editor")];
    s.tasks = [task, blocked];
    s.runs = [{ ...manualRun("editor"), id: "manual", task: "pending" }];
    s.messages = [
      {
        id: "mail",
        task: task.id,
        agent: "editor",
        text: "Review",
        ack: false,
        due: "",
      },
    ];
    s.window.unread = 1;
    s.window.blocked = [blocked.id];
    s.window.total = 5;
  } else if (scope === "handoffs") {
    s.messages = reply("dashboard", token).messages;
  } else if (scope === "work") {
    s.tasks = [task];
  } else if (scope === "task") {
    s.tasks = token === first ? [task] : [{
      ...task,
      title: "Revised calendar",
      owner: "reviewer",
      criteria: "Verify updated scope",
    }];
    s.agents = [agentFixture("editor"), agentFixture("reviewer")];
    s.runs = [completed];
  } else if (scope === "run") {
    if (record === "manual") {
      s.runs = [{ ...manualRun("editor"), id: "manual", task: "pending" }];
      return s;
    }
    s.runs = [completed];
    s.attempts = [
      {
        run: completed.id,
        number: 1,
        started: 1,
        ended: 2,
        outcome: "succeeded",
        runtime: "manual",
        skill_digest: "",
        tokens: 125,
        cost: null,
      },
    ];
  } else if (scope === "roster" || scope === "schedule_options") {
    s.agents = [agentFixture("editor"), agentFixture("other-member")];
    if (scope === "schedule_options") {
      s.tasks = [task, taskFixture("away", "Outside overview", "other-member")];
    } else if (record) {
      s.tasks = [task];
      s.runs = [{ ...completed, text: "" }];
    }
  } else if (scope === "memory") {
    s.notes = [
      { ...note, text: token === first ? note.text : "New outline" },
      { ...note, id: "other", text: "Different note" },
    ];
    s.window.total = 2;
  } else if (scope === "note") {
    s.notes = [
      {
        ...note,
        id: record,
        text:
          record === "other"
            ? "Different note"
            : token === first
              ? note.text
              : "New outline",
      },
    ];
    s.note_versions[record] = record === "other" ? 15 : token === first ? 7 : 8;
    s.review_dates[record] = "2030-01-03";
  } else throw Error("Unexpected view " + scope);
  return s;
}

function mount({
  extra = false,
  delayMemo,
  continuation,
  history,
  dashboard,
}: {
  extra?: boolean;
  delayMemo?: Promise<Snapshot>;
  continuation?: Promise<Snapshot>;
  history?: (scope: "activity" | "run", token: string) => Snapshot;
  dashboard?: (data: Snapshot, token: string) => void;
} = {}) {
  let generation = first;
  const reads: string[] = [];
  ipc.mockImplementation(async (command, request) => {
    if (
      command !== "desk" ||
      !request ||
      !("workspace" in request) ||
      request.workspace !== "sample" ||
      !("action" in request) ||
      !("args" in request) ||
      !request.args ||
      typeof request.args !== "object"
    )
      throw Error("Invalid request");
    if (request.action === "brief")
      return {
        summary: "", decision: "", risks: [], team: [],
        actions: extra && generation === first
          ? [{ id: "copy", subject: "Review newsletter", kind: "handoff", objective: "", agent: "editor" }]
          : [],
      };
    if (request.action === "preview")
      return { input: "Old instructions", runtime: "manual", plan: "old-plan" };
    if (request.action === "note") throw faultFixture("refresh_required");
    if (request.action !== "state") throw Error("Unexpected action");
    const args = request.args;
    const view =
      "view" in args && typeof args.view === "string" ? args.view : "full";
    reads.push(view);
    const id =
      "record" in args && typeof args.record === "string" ? args.record : "";
    if (view === "skills") {
      if (reads.filter((r) => r === "skills").length === 1)
        throw faultFixture("busy");
      const data = emptySnapshot();
      data.window = {
        ...reply("dashboard", generation).window!,
        scope: view,
        total: 0,
      };
      return data;
    }
    if (view === "note" && id === note.id && delayMemo) return delayMemo;
    if (view === "dashboard") {
      if (continuation && "part" in args) return continuation;
      const state = reply(view, generation);
      dashboard?.(state, generation);
      if (continuation && state.window) {
        state.window.more = "next";
        state.tasks = [task];
      }
      return state;
    }
    if (!("known" in args) || args.known !== generation)
      throw faultFixture("refresh_required");
    if (history && (view === "activity" || view === "run"))
      return history(view, generation);
    return reply(view, generation, id);
  });
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  render(
    <QueryClientProvider client={client}>
      <PreferencesProvider>
        <Desk
          workspace="sample"
          spaces={["sample"]}
          select={vi.fn()}
          picker={null}
        />
      </PreferencesProvider>
    </QueryClientProvider>,
  );
  return {
    reads,
    advanceWithoutPolling: () => {
      generation = second;
    },
    refresh: async (token = second) => {
      generation = token;
      await act(async () => {
        await client.invalidateQueries({ queryKey: ["sample", "state"] });
      });
    },
  };
}
const request = (args: Record<string, string>) => ({
  workspace: "sample",
  action: "state",
  args,
});
async function click(name: string | RegExp) {
  fireEvent.click(await screen.findByRole("button", { name }));
}
function close() {
  fireEvent.click(
    within(screen.getByRole("dialog")).getByRole("button", { name: "Close" }),
  );
}

it("renders Today totals from the overview without opening detail or guessing missing dependency state", async () => {
  const { reads } = mount();
  await screen.findByRole("button", { name: "Open tasks 143" });
  expect(screen.getByRole("button", { name: "Inbox 2" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Needs review 1" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Active agents 1" })).toBeTruthy();
  fireEvent.click(screen.getByText(/Blocked work/));
  expect(screen.getByText(/Dependencies · awaiting-review/)).toBeTruthy();
  expect(screen.queryByText(/Dependencies · already-complete/)).toBeNull();
  expect(ipc).toHaveBeenCalledWith("desk", request({ view: "dashboard" }));
  expect(new Set(reads)).toEqual(new Set(["dashboard"]));
});

it("counts every unread handoff but prioritizes decisions over the single Today preview", async () => {
  const { reads, refresh } = mount({
    dashboard(s, token) {
      s.window!.unread = token === first ? 10001 : 10000;
      if (token !== first) {
        s.runs = [];
        s.messages[0] = { ...s.messages[0], id: "next", task: "next-task" };
      }
    },
  });
  await screen.findByRole("button", { name: "Inbox 10002" });
  expect(screen.getByRole("button", { name: "Needs review 1" })).toBeTruthy();
  expect(screen.getAllByRole("button", { name: /pending.*editor/ })).toHaveLength(2);
  expect(screen.queryByText(/Hand off · calendar/)).toBeNull();
  await refresh();
  await screen.findByRole("button", { name: "Inbox 10000" });
  expect(screen.getByText("Hand off · next-task → editor")).toBeTruthy();
  expect(screen.queryByText(/pending · editor/)).toBeNull();
  expect(new Set(reads)).toEqual(new Set(["dashboard"]));
});

it("refreshes the overview immediately when a list opens during a worker commit", async () => {
  const { reads, advanceWithoutPolling } = mount();
  await screen.findByRole("heading", { name: "Today" });
  advanceWithoutPolling();
  await click("Work");
  await waitFor(() => expect(reads).toEqual(["dashboard", "work", "dashboard", "work"]), {
    timeout: 1800,
  });
  await screen.findByRole("button", { name: /Review calendar/ });
  // The navigation badge refreshes the brief independently of list reads.
  const lastState = ipc.mock.calls.filter(([, p]) =>
    p && "action" in p && p.action === "state",
  ).at(-1);
  expect(lastState).toEqual([
    "desk",
    request({ view: "work", known: second, offset: "0", query: "" }),
  ]);
  expect(screen.queryByRole("alert")).toBeNull();
});

it("combines owner actions with indexed messages and drops settled actions on refresh", async () => {
  const { refresh } = mount({ extra: true });
  await click("Inbox 3");
  await screen.findByText("Review newsletter");
  expect(screen.getByRole("button", { name: "Acknowledge" })).toBeTruthy();
  expect(screen.getByRole("button", { name: /pending.*editor/ })).toBeTruthy();
  await refresh();
  await screen.findByRole("button", { name: "Inbox 2" });
  expect(screen.queryByText("Review newsletter")).toBeNull();
});

it("opens Inbox through handoffs and reads only the selected run's evidence at the refreshed token", async () => {
  const { reads, advanceWithoutPolling } = mount();
  await screen.findByRole("heading", { name: "Today" });
  advanceWithoutPolling();
  await click("Inbox 2");
  await screen.findByRole("button", { name: "Acknowledge" });
  expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "handoffs", known: second, offset: "0", query: "" }),
  );
  await click(/pending.*editor/);
  const modal = within(await screen.findByRole("dialog"));
  await modal.findByLabelText(/Result/);
  expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "run", known: second, record: "manual" }),
  );
  expect(new Set(reads)).toEqual(new Set(["dashboard", "handoffs", "run"]));
});

it("loads Work and the selected task incrementally, opening related run metadata only on demand", async () => {
  const { reads } = mount();
  await click("Work");
  await click(/Review calendar/);
  const detail = within(
    await screen.findByRole("dialog", { name: "Task · sample" }),
  );
  const run = await detail.findByRole("button", { name: /succeeded/ });
  expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "work", known: first, offset: "0", query: "" }),
  );
  expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "task", known: first, record: "calendar" }),
  );
  expect(new Set(reads)).toEqual(new Set(["dashboard", "work", "task"]));
  fireEvent.click(run);
  const panel = within(
    await screen.findByRole("dialog", { name: "Activity · sample" }),
  );
  await panel.findByText(/Tokens · 125/);
  expect(panel.getByText("Calendar draft")).toBeTruthy();
  expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "run", known: first, record: "r1" }),
  );
  expect(new Set(reads)).toEqual(new Set(["dashboard", "work", "task", "run"]));
});

it("updates open task details, preserves handoff text and retires an old preview", async () => {
  const { refresh } = mount();
  await click("Work");
  await click(/Review calendar/);
  const dialog = within(await screen.findByRole("dialog"));
  fireEvent.click(await dialog.findByRole("button", { name: /Preview/ }));
  await dialog.findByText("Old instructions");
  fireEvent.click(dialog.getByText("Hand off", { selector: "summary" }));
  const note = await dialog.findByLabelText(/Proposed action/);
  fireEvent.change(note, { target: { value: "Not sent" } });
  await refresh();
  await dialog.findByText(/Revised calendar/);
  expect(dialog.getByText("Verify updated scope")).toBeTruthy();
  expect(dialog.getByDisplayValue("Not sent")).toBe(note);
  expect(dialog.getByRole("alert").textContent).toContain(
    "Review the current task before sending",
  );
  expect(
    dialog.getByRole("button", { name: "Hand off" }).hasAttribute("disabled"),
  ).toBe(true);
  expect(dialog.getByDisplayValue("reviewer")).toBeTruthy();
  expect(dialog.queryByText("Old instructions")).toBeNull();
  expect(dialog.queryByText("Run now")).toBeNull();
  expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "task", known: second, record: task.id }),
  );
  fireEvent.click(dialog.getByRole("button", { name: "Edit" }));
  expect(await screen.findByDisplayValue("Revised calendar")).toBeTruthy();
});

it("pins the note editor version across an overview refresh and reloads the next opening", async () => {
  const { reads, refresh } = mount();
  await click("Memory");
  await click(/Private outline/);
  const editor = within(await screen.findByRole("dialog"));
  await editor.findByText("memo · v7");
  expect(editor.getByDisplayValue("2030-01-03")).toBeTruthy();
  expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "note", record: "memo", known: first }),
  );
  fireEvent.change(editor.getByDisplayValue("Private outline"), {
    target: { value: "Unsaved draft" },
  });
  await refresh();
  await screen.findByText("New outline");
  expect(editor.getByDisplayValue("Unsaved draft")).toBeTruthy();
  expect(editor.getByText("memo · v7")).toBeTruthy();
  expect(reads.filter((x) => x === "note")).toHaveLength(1);
  fireEvent.click(editor.getByRole("button", { name: "Save" }));
  await editor.findByRole("alert");
  expect(ipc).toHaveBeenCalledWith("desk", {
    workspace: "sample",
    action: "note",
    args: expect.objectContaining({
      id: "memo",
      version: "7",
      text: "Unsaved draft",
    }),
  });
  close();
  await click(/New outline/);
  await screen.findByText("memo · v8");
  expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "note", record: "memo", known: second }),
  );
  expect(new Set(reads)).toEqual(new Set(["dashboard", "memory", "note"]));
});

it("drops a closed editor’s delayed record when another note opens", async () => {
  let release: (data: Snapshot) => void;
  const pending = new Promise<Snapshot>((resolve) => {
    release = resolve;
  });
  const { reads } = mount({ delayMemo: pending });
  await click("Memory");
  await click(/Private outline/);
  await waitFor(() => expect(reads).toContain("note"));
  close();
  await click(/Different note/);
  const other = within(await screen.findByRole("dialog"));
  await other.findByText("other · v15");
  await waitFor(() =>
    expect(document.activeElement?.matches("textarea,select,input")).toBe(true),
  );
  await act(async () => {
    release(reply("note", first, "memo"));
    await pending;
  });
  expect(other.getByText("other · v15")).toBeTruthy();
  expect(other.getByDisplayValue("Different note")).toBeTruthy();
  expect(other.queryByText("memo · v7")).toBeNull();
  expect(reads).not.toContain("full");
});

it("keeps an overview private until the last matching part arrives", async () => {
  let release: (data: Snapshot) => void;
  const continuation = new Promise<Snapshot>((resolve) => {
    release = resolve;
  });
  const { reads } = mount({ continuation });
  await waitFor(() =>
    expect(ipc).toHaveBeenCalledWith(
      "desk",
      request({ view: "dashboard", known: first, part: "next" }),
    ),
  );
  expect(screen.queryByText(task.title)).toBeNull();
  expect(screen.queryByRole("button", { name: "Open tasks 143" })).toBeNull();
  const part = emptySnapshot();
  part.window = reply("dashboard", first).window;
  part.tasks = [blocked];
  await act(async () => {
    release(part);
    await continuation;
  });
  await screen.findByText(blocked.title);
  expect(screen.getByText(task.title)).toBeTruthy();
  expect(new Set(reads)).toEqual(new Set(["dashboard"]));
});

it("does not enable edits when the returned note belongs to a different generation", async () => {
  const late = reply("note", second, note.id);
  const { reads } = mount({ delayMemo: Promise.resolve(late) });
  await click("Memory");
  await click(/Private outline/);
  const editor = within(await screen.findByRole("dialog"));
  await editor.findByRole("alert");
  expect(editor.queryByRole("button", { name: "Save" })).toBeNull();
  expect(editor.queryByDisplayValue("New outline")).toBeNull();
  expect(reads).not.toContain("full");
});

it("retains manual result input across unrelated workspace writes", async () => {
  const { refresh, reads } = mount();
  fireEvent.click(
    (await screen.findAllByRole("button", { name: /pending.*editor/ }))[0],
  );
  const modal = within(await screen.findByRole("dialog"));
  const text = await modal.findByLabelText(/Result/);
  fireEvent.change(text, { target: { value: "local draft" } });
  await refresh();
  expect(modal.getByDisplayValue("local draft")).toBe(text);
  expect(reads.filter((x) => x === "run")).toHaveLength(1);
});

function activity(scope: "activity" | "run", token: string) {
  const s = reply("run", token);
  s.window!.scope = scope;
  s.runs[0] = {
    ...completed,
    status: token === first ? "running" : "succeeded",
    decision: token === first ? "" : "pending",
    text: token === first ? "" : token === second ? "Review me" : "New version",
    expires: 4102444800,
    fingerprint: token,
  };
  return s;
}

it("follows a live Activity run until review, then pins the draft and decision fingerprint", async () => {
  const { refresh, reads } = mount({ history: activity });
  await click("Activity");
  await click(/calendar.*running/i);
  const modal = within(await screen.findByRole("dialog"));
  await modal.findByRole("button", { name: "Cancel" });
  await refresh();
  await modal.findByText("Review me", { selector: "pre" });
  fireEvent.click(modal.getByText("Edit"));
  const field = modal.getByDisplayValue("Review me");
  fireEvent.change(field, { target: { value: "Local edit" } });
  await refresh("c".repeat(64));
  await waitFor(() => expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "activity", known: "c".repeat(64), offset: "0", query: "" }),
  ));
  expect(reads.filter((v) => v === "run")).toHaveLength(2);
  expect(modal.getByDisplayValue("Local edit")).toBe(field);
  expect(modal.getByText("Review me", { selector: "pre" })).toBeTruthy();
  fireEvent.click(modal.getByRole("button", { name: "Reject" }));
  expect(ipc).toHaveBeenLastCalledWith("desk", {
    workspace: "sample",
    action: "decide",
    args: { id: completed.id, fingerprint: second, decision: "rejected" },
  });
});

it.each(["run", "attempt"])("rejects mismatched %s evidence in a matching generation", async (field) => {
  mount({
    history: (scope, token) => {
      const s = activity(scope, token);
      if (scope === "run") {
        if (field === "run") s.runs[0].id = "foreign";
        else s.attempts[0].run = "foreign";
      }
      return s;
    },
  });
  await click("Activity");
  await click(/calendar.*running/i);
  const modal = within(await screen.findByRole("dialog"));
  await modal.findByRole("alert");
  expect(modal.queryByRole("button", { name: "Cancel" })).toBeNull();
});

it("reports a stale pinned run when the worker commits before the detail opens", async () => {
  const { advanceWithoutPolling } = mount();
  const [manual] = await screen.findAllByRole("button", { name: /pending.*editor/ });
  advanceWithoutPolling();
  fireEvent.click(manual);
  const modal = within(await screen.findByRole("dialog"));
  await modal.findByRole("alert");
  expect(modal.queryByLabelText(/Result/)).toBeNull();
});

it("retries a failed collection even when its overview is unchanged", async () => {
  const { reads } = mount();
  await click("Skills");
  await screen.findByRole("alert");
  const retry = screen.getAllByRole("button", { name: "Retry" }).at(-1)!;
  fireEvent.click(retry);
  await waitFor(() =>
    expect(reads.filter((x) => x === "skills")).toHaveLength(2),
  );
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

it("opens the selected member and resolves latest run evidence without reading the whole archive", async () => {
  const { reads } = mount();
  await click("Agents");
  await click(/editor.*Editor/);
  const editor = within(await screen.findByRole("dialog"));
  const link = await editor.findByRole("button", { name: /Activity.*succeeded/i });
  expect(editor.getByRole("button", { name: /Review calendar/ })).toBeTruthy();
  expect(ipc).toHaveBeenCalledWith(
    "desk",
    request({ view: "roster", known: first, record: "editor" }),
  );
  expect(editor.queryByText("Calendar draft")).toBeNull();
  fireEvent.click(link);
  expect(await screen.findByText("Calendar draft")).toBeTruthy();
  expect(reads).toContain("run");
  expect(reads).not.toContain("full");
});

it("loads unassigned member choices and all schedule task IDs without expanding history", async () => {
  const { reads } = mount();
  await click("Agents");
  await click("New agent");
  const editor = within(await screen.findByRole("dialog"));
  expect(await editor.findByRole("option", { name: "other-member" })).toBeTruthy();
  expect(ipc).toHaveBeenCalledWith("desk", request({ view: "roster", known: first }));
  close();
  await click("Schedules");
  await click("New schedule");
  const schedule = within(await screen.findByRole("dialog"));
  expect(await schedule.findByRole("option", { name: "away" })).toBeTruthy();
  expect(ipc).toHaveBeenCalledWith("desk", request({ view: "schedule_options", known: first }));
  expect(reads).not.toContain("full");
});
