import { emptySnapshot } from "./fixtures";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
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
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { App } from "./App";
import type { Snapshot } from "./api";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.setConfig({ testTimeout: 30000 });
const ipc = vi.mocked(invoke);
const network = vi.fn(() => {
  throw Error("Unexpected network request");
});
beforeAll(() => {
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
  localStorage.clear();
  expect(network).not.toHaveBeenCalled();
  vi.resetAllMocks();
});

// Deliberately reuse every local ID. Workspace names remain visible in the
// switcher, so the content markers are distinct from the workspace slugs.
function snapshot(marker: string): Snapshot {
  return {
    ...emptySnapshot(),
    agents: [
      {
        id: "editor",
        name: marker + " role",
        manager: "owner",
        role: "Editor",
        goal: "",
        runtime: "manual",
        skill: "brief",
        status: "active",
        kind: "agent",
        department: "",
      },
    ],
    tasks: [
      {
        id: "t1",
        title: marker + " assignment",
        owner: "editor",
        priority: "high",
        due: "",
        criteria: "",
        dependencies: "",
        branch: "",
        link: "",
        collaborators: "",
        status: "claimed",
      },
    ],
    skills: [
      {
        id: "brief",
        name: "Brief",
        text: marker + " instructions",
        description: "",
        path: marker + "/SKILL.md",
        digest: "edition",
        reviewed: true,
      },
    ],
    notes: [
      {
        id: "memo",
        text: marker + " private note",
        scope: "private",
        source: "owner",
        confidence: "high",
        status: "active",
        pinned: false,
      },
    ],
    schedules: [
      {
        id: "daily",
        agent: "editor",
        task: "t1",
        time: "08:00",
        zone: "UTC",
        rule: "daily",
        enabled: true,
        revision: 1,
      },
    ],
    events: [
      {
        id: "e1",
        action: marker + " event",
        version: "1",
        actor: "owner",
        at: 1,
      },
    ],
    messages: [],
    runs: [],
    paused: false,
    used: 1,
    limit: marker === "iris" ? 31 : 72,
  };
}
function pending() {
  let release: (value: unknown) => void;
  const promise = new Promise<unknown>((resolve) => {
    release = resolve;
  });
  return {
    promise,
    finish: async (value: unknown) =>
      act(async () => {
        release(value);
        await promise;
      }),
  };
}
function start(
  delayed: Partial<
    Record<
      "state" | "next" | "backup" | "mcp-profile" | "older",
      ReturnType<typeof pending>
    >
  > = {},
) {
  vi.stubGlobal("fetch", network);
  ipc.mockImplementation(async (command, params) => {
    if (
      command !== "desk" ||
      !params ||
      !("workspace" in params) ||
      !("action" in params) ||
      !("args" in params) ||
      !params.args ||
      typeof params.args !== "object"
    )
      throw Error("Unexpected IPC envelope");
    const { workspace, action, args } = params;
    if (workspace === "" && action === "workspaces") return ["north", "south"];
    if (workspace !== "north" && workspace !== "south")
      throw Error("Unexpected workspace");
    const marker = workspace === "north" ? "iris" : "cedar";
    const lag = workspace === "north" ? delayed : {};
    switch (action) {
      case "state":
        return lag.state?.promise ?? snapshot(marker);
      case "next":
        return (
          lag.next?.promise ?? [
            { utc: 123, local: marker + " slot", brief: false },
          ]
        );
      case "doctor":
        return { version: "test", root: marker + "/data" };
      case "catalog":
        return [];
      case "backup":
        return lag.backup?.promise ?? { path: marker + "/backup" };
      case "mcp-profile":
        return lag["mcp-profile"]?.promise ?? profile(marker);
      case "activity-settings":
        return {
          entries: 500,
          days: workspace === "north" ? 14 : 28,
          version: "100",
          cleared_through: "0",
        };
      case "history":
        if ("before" in args) return lag.older?.promise ?? [];
        return Array.from(
          { length: workspace === "north" ? 100 : 1 },
          (_, i) => ({
            id: "e" + i,
            version: String(100 - i),
            action: marker + " log " + i,
            at: 1,
            actor: "owner",
          }),
        );
      case "budget":
        return { ok: true };
      default:
        throw Error("Unexpected IPC operation " + String(action));
    }
  });
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, staleTime: 800, gcTime: 0 } },
  });
  render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
  const user = userEvent.setup();
  const switchTo = async (space: "north" | "south") => {
    await user.selectOptions(await screen.findByLabelText("Workspace"), space);
    await screen.findByText(
      (space === "north" ? "iris" : "cedar") + " assignment",
    );
  };
  const click = async (name: string) =>
    user.click(await screen.findByRole("button", { name }));
  return { client, user, switchTo, click };
}
function profile(marker: string) {
  return {
    name: marker,
    endpoint: "https://" + marker + ".example.invalid/mcp",
    tool: "echo",
    credential_target:
      "AgentDesk/mcp/" + (marker === "iris" ? "a" : "b").repeat(64),
  };
}
function absent(marker: string) {
  expect(document.body.innerHTML).not.toContain(marker);
  expect(JSON.stringify(localStorage)).not.toContain(marker);
  for (const field of document.querySelectorAll("input,textarea")) {
    if (
      field instanceof HTMLInputElement ||
      field instanceof HTMLTextAreaElement
    )
      expect(field.value).not.toContain(marker);
  }
}

it("discards a late initial snapshot after switching while the first workspace loads", async () => {
  const state = pending();
  const { switchTo, client } = start({ state });
  await waitFor(() =>
    expect(ipc).toHaveBeenCalledWith("desk", {
      workspace: "north",
      action: "state",
      args: { view: "dashboard" },
    }),
  );
  await switchTo("south");
  await state.finish(snapshot("iris"));
  await waitFor(() =>
    expect(client.getQueryState(["north", "state", { alerts: false }])).toBeUndefined(),
  );
  expect(client.getQueryData(["south", "state", { alerts: false }])).toEqual(
    snapshot("cedar"),
  );
  expect(screen.getByText("cedar assignment")).toBeTruthy();
  absent("iris");
});

it("keeps memory, skill paths and scheduled jobs scoped during round-trip searches", async () => {
  const next = pending();
  const { switchTo } = start({ next });
  await screen.findByText("iris assignment");
  expect(ipc).toHaveBeenCalledWith("desk", {
    workspace: "north",
    action: "next",
    args: { id: "daily" },
  });
  const search = (value: string) =>
    fireEvent.change(screen.getByLabelText("Search workspace"), {
      target: { value },
    });
  search("iris");
  expect(screen.getByText("iris private note")).toBeTruthy();
  expect(screen.getByText("iris/SKILL.md")).toBeTruthy();
  await switchTo("south");
  expect(screen.getByDisplayValue("")).toBe(
    screen.getByLabelText("Search workspace"),
  );
  await screen.findByText(/cedar slot/);
  await next.finish([{ utc: 123, local: "iris slot", brief: false }]);
  absent("iris");
  search("iris");
  expect(screen.getByText("No results")).toBeTruthy();
  search("cedar");
  expect(screen.getByText("cedar private note")).toBeTruthy();
  expect(screen.getByText("cedar/SKILL.md")).toBeTruthy();
  await switchTo("north");
  await screen.findByText(/iris slot/);
  absent("cedar");
});

it("drops pending file and tool responses, clears unsaved settings and writes to the selected workspace", async () => {
  const backup = pending(),
    tool = pending();
  const { switchTo, click, user } = start({ backup, "mcp-profile": tool });
  await screen.findByText("iris assignment");
  await click("Settings");
  await screen.findByText("iris/data");
  fireEvent.change(screen.getByLabelText(/Run limit/), {
    target: { value: "998" },
  });
  await click("Load local MCP profile");
  await click("Backup");
  for (const action of ["mcp-profile", "backup"])
    expect(ipc).toHaveBeenCalledWith("desk", {
      workspace: "north",
      action,
      args: {},
    });
  await switchTo("south");
  await click("Settings");
  await screen.findByText("cedar/data");
  await click("Load local MCP profile");
  await screen.findByText(profile("cedar").endpoint);
  await tool.finish(profile("iris"));
  await backup.finish({ path: "iris/backup" });
  absent("iris");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.getByText(profile("cedar").endpoint)).toBeTruthy();
  const limit = screen.getByLabelText(/Run limit/);
  expect(limit).toBe(screen.getByDisplayValue("72"));
  fireEvent.change(limit, { target: { value: "73" } });
  await user.click(
    within(limit.closest("form")!).getByRole("button", { name: "Save" }),
  );
  expect(ipc).toHaveBeenCalledWith("desk", {
    workspace: "south",
    action: "budget",
    args: { limit: "73" },
  });
  expect(ipc).not.toHaveBeenCalledWith(
    "desk",
    expect.objectContaining({ workspace: "north", action: "budget" }),
  );
  expect(ipc).not.toHaveBeenCalledWith(
    "desk",
    expect.objectContaining({ action: "mcp-echo" }),
  );
});

it("resets the activity filter, history cursor and retention form despite a late history page", async () => {
  const older = pending();
  const { switchTo, click, user } = start({ older });
  await screen.findByText("iris event");
  await click("Activity");
  await click("History");
  await screen.findByText("iris log 0");
  await user.click(screen.getByText("History settings"));
  expect(await screen.findByDisplayValue("14")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Filter"), {
    target: { value: "iris log 0" },
  });
  await click("Older");
  expect(ipc).toHaveBeenCalledWith("desk", {
    workspace: "north",
    action: "history",
    args: { before: "1" },
  });
  await switchTo("south");
  expect(screen.getByText("cedar event")).toBeTruthy();
  await click("Activity");
  await click("History");
  await screen.findByText("cedar log 0");
  await user.click(screen.getByText("History settings"));
  expect(await screen.findByDisplayValue("28")).toBeTruthy();
  await older.finish([
    {
      id: "e0",
      version: "0",
      action: "iris older page",
      actor: "owner",
      at: 1,
    },
  ]);
  absent("iris");
  expect(screen.getByText("cedar log 0")).toBeTruthy();
  expect(
    screen.getByRole("button", { name: "Newer" }).hasAttribute("disabled"),
  ).toBe(true);
  expect(ipc).toHaveBeenCalledWith("desk", {
    workspace: "south",
    action: "history",
    args: {},
  });
  expect(ipc).not.toHaveBeenCalledWith("desk", {
    workspace: "south",
    action: "history",
    args: { before: "1" },
  });
});
