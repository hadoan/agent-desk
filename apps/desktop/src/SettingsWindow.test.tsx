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
import type { Snapshot } from "./api";
import { agentFixture, emptySnapshot, taskFixture } from "./fixtures";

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
  vi.unstubAllGlobals();
  vi.resetAllMocks();
  localStorage.clear();
});

function snapshot(scope: string, token: string): Snapshot {
  const s = emptySnapshot();
  s.window = {
    scope,
    token,
    total: 0,
    offset: 0,
    open_tasks: 0,
    blocked: [],
    failures: [],
    unchanged: false,
  };
  s.events = [
    { at: 1, version: "1", actor: "owner", action: "revision", id: token },
  ];
  if (scope === "settings") {
    s.limit = token === first ? 107 : 847;
    s.agents = [agentFixture("editor")];
    s.tasks = [
      {
        ...taskFixture("t1", "Claimed title", "editor"),
        criteria: "Verify before merging",
      },
      { ...taskFixture("t2", "", ""), status: "open" },
    ];
    s.skills = [
      {
        id: "draft-method",
        name: "",
        text: "",
        path: "",
        description: "",
        digest: "",
        reviewed: false,
      },
    ];
    s.policy = {
      version: 5,
      mode: "manual",
      capabilities: ["Local Git"],
      restrictions: [
        { scope: "skill", id: "draft-method", capability: "Local Git" },
      ],
    };
    s.connections.editor = { model: token, provider: "wasm-v1", revision: "1" };
    s.schedules = [
      {
        agent: "editor",
        id: "daily",
        task: "t1",
        zone: "UTC",
        time: "08:00",
        rule: "daily",
        revision: 1,
        enabled: true,
      },
    ];
    s.localGrants.other = { agent: "editor", due: 1, model: "module" };
    s.toolReceipts.receipt = {
      name: "echo fixture",
      agent: "editor",
      task: "t1",
      tool: "echo",
      fingerprint: "digest",
      outcome: "verified",
      at: 1,
    };
    s.window.total = 10;
  }
  return s;
}

function setup(
  pending?: Promise<Snapshot>,
  unread?: (token: string) => string[],
) {
  let token = first;
  const reads: string[] = [];
  ipc.mockImplementation(async (command, request) => {
    if (
      command !== "desk" ||
      !request ||
      !("action" in request) ||
      !("args" in request) ||
      !request.args ||
      typeof request.args !== "object"
    )
      throw Error("Invalid request");
    if (request.action === "doctor") return { version: "test", root: "local" };
    if (request.action === "catalog") return [];
    if (request.action === "export-template")
      return { agents: [], schedules: [], skills: [] };
    if (request.action === "permission") return { ok: true };
    if (request.action !== "state") throw Error("Unexpected action");
    const args = request.args;
    const scope =
      "view" in args && typeof args.view === "string" ? args.view : "full";
    reads.push(scope);
    if (scope === "dashboard" || scope === "dashboard_alerts") {
      const state = snapshot(scope, token);
      const ids = unread?.(token) ?? [];
      state.window!.unread = ids.length;
      if (scope === "dashboard_alerts") state.window!.unread_ids = ids;
      if (ids.length)
        state.messages.push({
          id: ids[0],
          task: "task",
          agent: "editor",
          ack: false,
          due: "",
          text: "Private message",
        });
      return state;
    }
    if (scope !== "settings" || !("known" in args) || args.known !== token)
      throw Error("Unexpected state read");
    if (pending && token === second) return pending;
    return snapshot(scope, token);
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
    advance: () => {
      token = second;
    },
    refresh: async (next = second) => {
      token = next;
      await act(async () => {
        await client.invalidateQueries({ queryKey: ["sample", "state"] });
      });
    },
  };
}
async function openSettings() {
  await screen.findByRole("heading", { name: "Today" });
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  await screen.findByRole("navigation", { name: "Jump to settings" });
}
it.each([
  {},
  { workflows: "true" },
  { restrictions: "true" },
  { workflows: "true", restrictions: "true" },
])("exports only explicitly selected template fields %j", async (args) => {
  setup();
  await openSettings();
  const workflows = screen.getByRole("checkbox", {
    name: "Include workflow drafts",
    description: /Task and run links and all evidence are removed/,
  });
  const restrictions = screen.getByRole("checkbox", {
    name: "Include portable restrictions",
    description: /Templates never grant permissions/,
  });
  expect((workflows as HTMLInputElement).checked).toBe(false);
  expect((restrictions as HTMLInputElement).checked).toBe(false);
  if ("workflows" in args) fireEvent.click(workflows);
  if ("restrictions" in args) fireEvent.click(restrictions);
  expect(ipc).not.toHaveBeenCalledWith(
    "desk",
    expect.objectContaining({ action: "export-template" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Export template" }));
  expect(ipc).toHaveBeenCalledWith("desk", {
    workspace: "sample",
    action: "export-template",
    args,
  });
  await screen.findByRole("dialog");
});
it("loads only the Settings collection, retaining scope IDs, Git criteria, device grants and MCP receipts", async () => {
  const { reads } = setup();
  await openSettings();
  expect(ipc).toHaveBeenCalledWith("desk", {
    workspace: "sample",
    action: "state",
    args: { view: "settings", known: first },
  });
  expect(screen.getByText("by Corely")).toBeTruthy();
  expect(screen.getByText("An open-source platform for managing humans and AI agents.")).toBeTruthy();
  expect(screen.getByText("https://agentdesk.corely.one")).toBeTruthy();
  expect(screen.getByText("https://github.com/hadoan/agent-desk")).toBeTruthy();
  expect(screen.getByText("Apache-2.0 (proposed)")).toBeTruthy();
  expect(screen.getByText("Agent Desk runs independently of Corely.")).toBeTruthy();
  expect(screen.getByDisplayValue("107")).toBeTruthy();
  expect(screen.getByText("Preview next start")).toBeTruthy();
  expect(screen.getByText("Authorized once · other · editor")).toBeTruthy();
  expect(screen.getByText("echo fixture · t1 · editor")).toBeTruthy();
  const git = within(screen.getByRole("group", { name: "Git" }));
  const task = git.getByLabelText("Task");
  expect(within(task).getByText(/Claimed title/)).toBeTruthy();
  expect(within(task).queryByText(/t2/)).toBeNull();
  fireEvent.change(task, { target: { value: "t1" } });
  expect(git.getByText(/Verify before merging/)).toBeTruthy();
  const scope = screen.getByLabelText("Scope");
  fireEvent.change(scope, { target: { value: "task" } });
  expect(within(screen.getByLabelText("ID")).getByText("t2")).toBeTruthy();
  fireEvent.change(scope, { target: { value: "skill" } });
  fireEvent.click(screen.getByRole("checkbox", { name: "Local Git" }));
  expect(ipc).toHaveBeenCalledWith("desk", {
    workspace: "sample",
    action: "permission",
    args: {
      scope: "skill",
      id: "draft-method",
      allow: "true",
      version: "5",
      capability: "Local Git",
    },
  });
  expect(new Set(reads)).toEqual(new Set(["dashboard", "settings"]));
  expect(ipc).not.toHaveBeenCalledWith(
    "desk",
    expect.objectContaining({ action: "mcp-profile" }),
  );
});

it("establishes a private baseline on opt-in and alerts on a same-count swap beyond the preview", async () => {
  const notify = vi.fn();
  vi.stubGlobal(
    "Notification",
    class {
      static permission = "granted";
      constructor(title: string, options: NotificationOptions) {
        notify(title, options);
      }
      close() {}
    },
  );
  const third = "c".repeat(64);
  const { reads, refresh, advance } = setup(undefined, (token) => {
    if (token === first) return ["one"];
    if (token === second) return ["one", "two"];
    if (token === third) return ["one", "three"];
    return ["three"];
  });
  await openSettings();
  const alerts = screen.getByLabelText("Desktop notifications");
  const limit = screen.getByLabelText(/Run limit/);
  fireEvent.change(limit, { target: { value: "399" } });
  expect(reads).not.toContain("dashboard_alerts");
  advance();
  fireEvent.click(alerts);
  await screen.findByRole("button", { name: "Inbox 2" });
  await waitFor(() =>
    expect(ipc).toHaveBeenCalledWith("desk", {
      workspace: "sample",
      action: "state",
      args: { view: "dashboard_alerts" },
    }),
  );
  expect(notify).not.toHaveBeenCalled();
  expect(screen.getByDisplayValue("399")).toBe(limit);
  await refresh(third);
  await waitFor(() => expect(notify).toHaveBeenCalledTimes(1));
  expect(notify).toHaveBeenCalledWith("Agent Desk", {
    body: "Your inbox needs attention.",
    tag: "agentdesk-inbox",
    silent: true,
  });
  expect(screen.getByRole("button", { name: "Inbox 2" })).toBeTruthy();
  await refresh("d".repeat(64));
  await screen.findByRole("button", { name: "Inbox 1" });
  expect(notify).toHaveBeenCalledTimes(1);
  const prior = reads.filter((scope) => scope === "dashboard").length;
  fireEvent.click(alerts);
  await waitFor(() =>
    expect(reads.filter((scope) => scope === "dashboard")).toHaveLength(
      prior + 1,
    ),
  );
  expect(notify).toHaveBeenCalledTimes(1);
});

it("refreshes a pristine run limit in place when another client edits it", async () => {
  const { refresh } = setup();
  await openSettings();
  const limit = screen.getByLabelText(/Run limit/);
  expect(screen.getByDisplayValue("107")).toBe(limit);
  limit.focus();
  await refresh();
  await screen.findByText(second);
  expect(screen.getByDisplayValue("847")).toBe(limit);
  expect(document.activeElement).toBe(limit);
});

it("preserves form input across a same-workspace refresh until matching settings arrive", async () => {
  let resolve: (value: Snapshot) => void;
  const pending = new Promise<Snapshot>((done) => {
    resolve = done;
  });
  const { refresh, reads } = setup(pending);
  await openSettings();
  const limit = screen.getByLabelText(/Run limit/);
  fireEvent.change(limit, { target: { value: "215" } });
  await refresh();
  await waitFor(() =>
    expect(ipc).toHaveBeenCalledWith("desk", {
      workspace: "sample",
      action: "state",
      args: { view: "settings", known: second },
    }),
  );
  expect(screen.getByText(first)).toBeTruthy();
  expect(screen.getByDisplayValue("215")).toBe(limit);
  await act(async () => {
    resolve(snapshot("settings", second));
    await pending;
  });
  await screen.findByText(second);
  expect(screen.queryByText(first)).toBeNull();
  expect(screen.getByDisplayValue("215")).toBe(limit);
  expect(reads).not.toContain("full");
});
