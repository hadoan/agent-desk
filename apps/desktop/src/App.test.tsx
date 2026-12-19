import { agentFixture, emptySnapshot, faultFixture } from "./fixtures";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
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
import type { Run, Flow } from "./generated";
import type { Snapshot } from "./api";
function readyFlow(): Flow {
  return {
    id: "flow",
    name: "QA",
    blocked: "",
    status: "active",
    revision: 1,
    steps: [
      {
        id: "s1",
        title: "Acceptance gate",
        failures: [],
        automation: "manual",
        task: "",
        run: "",
        updated: 0,
        source_digest: "",
        recorded_by: "",
        actor: "owner",
        gate: true,
        when: "success",
        status: "ready",
        evidence: "",
        after: [],
      },
    ],
  };
}
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
// Native compilation may saturate the shared Windows runner during UI tests.
vi.setConfig({ testTimeout: 30000 });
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
  vi.resetAllMocks();
  localStorage.clear();
});
function fixture(spaces: string[] = [], runtime: "demo" | "codex" = "demo") {
  const requests: { workspace: string; action: string; args: object }[] = [];
  const s: Snapshot = {
    ...emptySnapshot(),
    agents: [
      {
        id: "cpo",
        name: "Product",
        manager: "owner",
        role: "CPO",
        goal: "Design",
        runtime,
        skill: "brief",
        status: "active",
        kind: "agent",
        department: "Product",
      },
    ],
    tasks: [
      {
        id: "DEMO-1",
        title: "Review calendar",
        owner: "cpo",
        priority: "high",
        due: "",
        criteria: "Check assumptions",
        dependencies: "",
        branch: "",
        link: "",
        collaborators: "",
        status: "claimed",
      },
    ],
    skills: [],
    notes: [],
    schedules: [],
    messages: [],
    events: [],
    runs: [],
    paused: false,
    limit: 10,
    used: 0,
  };
  const run: Run = {
    id: "draft-1",
    agent: "cpo",
    task: "DEMO-1",
    runtime: "demo",
    status: "succeeded",
    input: "Demo input",
    text: "A reviewable draft",
    destination: "Manual",
    fingerprint: "abc123",
    decision: "pending",
    receipt: "",
    created: 1,
    expires: 9999999999,
    attempt: 1,
  };
  if (runtime === "codex") {
    s.connections.cpo = {
      provider: "codex",
      model: "default",
      revision: "fixture",
      sha256: "a".repeat(64),
    };
    Object.assign(run, {
      runtime,
      status: "manual",
      decision: "",
      fingerprint: "",
      text: "",
      expires: 0,
    });
  }
  vi.mocked(invoke).mockImplementation(async (cmd, params) => {
    expect(cmd).toBe("desk");
    if (
      !params ||
      !("workspace" in params) ||
      typeof params.workspace !== "string" ||
      !("action" in params) ||
      typeof params.action !== "string" ||
      !("args" in params) ||
      !params.args ||
      typeof params.args !== "object"
    )
      throw Error("missing envelope");
    const r = {
      workspace: params.workspace,
      action: params.action,
      args: params.args,
    };
    requests.push(r);
    switch (r.action) {
      case "workspaces":
        return [...spaces];
      case "doctor":
        return { version: "0.1.0", root: "test" };
      case "catalog":
        return [];
      case "init":
        spaces.push(r.workspace);
        return { ok: true };
      case "state":
        return structuredClone(
          r.workspace === "other" ? { ...s, tasks: [] } : s,
        );
      case "brief":
        return { summary: "Morning summary", decision: "", risks: [] };
      case "preview":
        return { input: run.input, runtime, plan: "test-digest" };
      case "start":
        s.runs = [run];
        return { id: run.id };
      case "decide":
        run.decision = "approved";
        return { ok: true };
      case "handoffs-create":
        return { ...r.args, id: "card-1", revision: 1, status: "pending" };
      case "handoffs-list":
        return { items: [], total: 0 };
      case "flow_create":
      case "permission":
        return { ok: true };
      default:
        throw Error("unexpected command " + r.action);
    }
  });
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
  return { requests, user: userEvent.setup(), s, run, client };
}
describe("desktop actions", () => {
  it("creates a working copy from the selected run and opens Handoffs without approving", async () => {
    const { user, requests, s, run } = fixture(["demo"]);
    s.runs.push(run);
    await user.click(await screen.findByRole("button", { name: /^Inbox 1/ }));
    await user.click(await screen.findByRole("button", { name: /DEMO-1/ }));
    const panel = within(screen.getByRole("dialog"));
    await user.click(
      panel.getByText("Add to handoffs", { selector: "summary" }),
    );
    const text = await panel.findByRole("textbox", { name: /Draft text/ });
    expect((text as HTMLTextAreaElement).value).toBe(run.text);
    await user.click(panel.getByRole("button", { name: "Add to handoffs" }));
    await screen.findByRole("heading", { name: "Handoffs" });
    expect(
      requests.find((r) => r.action === "handoffs-create")?.args,
    ).toMatchObject({
      run: run.id,
      fingerprint: run.fingerprint,
      title: run.task,
      destination: run.destination,
      text: run.text,
    });
    expect(run.decision).toBe("pending");
  });
  it("refreshes CLI workspace creation without switching the active company or discarding setup", async () => {
    const names = ["north"];
    const { user, client, requests } = fixture(names);
    const picker = (await screen.findByLabelText(
      "Workspace",
    )) as HTMLSelectElement;
    names.unshift("alpha");
    await user.click(screen.getByRole("button", { name: "Retry" }));
    await screen.findByRole("option", { name: "alpha" });
    expect(picker.value).toBe("north");
    expect(
      requests.some((r) => r.workspace === "alpha" && r.action === "state"),
    ).toBe(false);
    await user.selectOptions(picker, "");
    const id = (await screen.findByLabelText(
      /^Workspace ID/,
    )) as HTMLInputElement;
    await user.type(id, "working");
    names.unshift("aaa");
    await act(async () => {
      await client.invalidateQueries({ queryKey: ["", "workspaces"] });
    });
    expect(id.value).toBe("working");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    const returned = (await screen.findByLabelText(
      "Workspace",
    )) as HTMLSelectElement;
    expect(returned.value).toBe("north");
    await user.selectOptions(returned, "alpha");
    await waitFor(() =>
      expect(
        requests.some((r) => r.workspace === "alpha" && r.action === "state"),
      ).toBe(true),
    );
  });
  it("starts at the first editable field, wraps keyboard focus and returns to the launcher on cancel", async () => {
    const { user, requests } = fixture(["demo"]);
    const launch = await screen.findByRole("button", { name: "New task" });
    launch.focus();
    await user.keyboard("{Enter}");
    const dialog = await screen.findByRole("dialog", { name: "Task · demo" });
    const editor = within(dialog);
    expect(dialog.getAttribute("aria-modal")).toBe("true");
    expect(document.activeElement).toBe(editor.getByLabelText(/^ID/));
    const close = editor.getByRole("button", { name: "Close" });
    const save = editor.getByRole("button", { name: "Save" });
    await user.tab({ shift: true });
    expect(document.activeElement).toBe(close);
    await user.tab({ shift: true });
    expect(document.activeElement).toBe(save);
    await user.tab();
    expect(document.activeElement).toBe(close);
    await user.keyboard("{Control>}k{/Control}{Alt>}3{/Alt}");
    expect(document.activeElement).toBe(close);
    // WebView2 sends cancel for both a backdrop click and Escape. jsdom does not.
    expect(dialog.getAttribute("closedby")).toBe("any");
    fireEvent(dialog, new Event("cancel", { cancelable: true }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(launch);
    expect(requests.some((r) => r.action === "task")).toBe(false);
  });
  it("keeps the original launcher through a replacement panel and skips read-only identifiers", async () => {
    const { user } = fixture(["demo"]);
    const launch = await screen.findByRole("button", {
      name: /Review calendar/,
    });
    launch.focus();
    await user.keyboard("{Enter}");
    const first = within(screen.getByRole("dialog"));
    expect(document.activeElement).toBe(
      first.getByRole("button", { name: "Close" }),
    );
    await user.tab();
    expect(document.activeElement).toBe(
      first.getByRole("button", { name: "Edit" }),
    );
    await user.keyboard("{Enter}");
    const edit = within(screen.getByRole("dialog"));
    expect(document.activeElement).toBe(edit.getByLabelText(/^Title/));
    edit.getByRole("button", { name: "Close" }).focus();
    await user.keyboard("{Enter}");
    expect(document.activeElement).toBe(launch);
  });
  it("announces a pending save, holds the dialog open and focuses a failed request without losing input", async () => {
    const { user } = fixture(["demo"]);
    await user.click(await screen.findByRole("button", { name: "New task" }));
    const dialog = screen.getByRole("dialog");
    const editor = within(dialog);
    await user.keyboard("design{Tab}Review");
    let reject: (error: unknown) => void;
    const pending = new Promise<never>((_, fail) => {
      reject = fail;
    });
    vi.mocked(invoke).mockReturnValueOnce(pending);
    editor.getByRole("button", { name: "Save" }).focus();
    await user.keyboard("{Enter}");
    expect(editor.getByRole("status").textContent).toBe("Saving…");
    expect(dialog.getAttribute("closedby")).toBe("none");
    const close = editor.getByRole("button", { name: "Close" });
    expect(document.activeElement).toBe(close);
    expect(close.getAttribute("aria-disabled")).toBe("true");
    await user.tab();
    expect(document.activeElement).toBe(close);
    fireEvent(dialog, new Event("cancel", { cancelable: true }));
    expect(screen.getByRole("dialog")).toBe(dialog);
    await act(async () => reject(faultFixture("conflict")));
    expect(dialog.getAttribute("closedby")).toBe("any");
    expect(document.activeElement).toBe(editor.getByRole("alert"));
    expect(editor.getByDisplayValue("Review")).toBeTruthy();
    await user.tab();
    expect(document.activeElement).toBe(editor.getByDisplayValue("design"));
  });
  it("falls back to the page when an approved item disappears from the inbox", async () => {
    const { user, s, run } = fixture(["demo"]);
    s.runs.push(run);
    await user.click(await screen.findByRole("button", { name: /^Inbox 1/ }));
    await user.click(await screen.findByRole("button", { name: /DEMO-1/ }));
    const decision = within(screen.getByRole("dialog"));
    decision.getByRole("button", { name: "Approve" }).focus();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(document.activeElement).toBe(screen.getByRole("main"));
  });
  it("moves focus to settings sections without contacting providers", async () => {
    const { user, requests } = fixture(["demo"]);
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    const links = within(
      await screen.findByRole("navigation", { name: "Jump to settings" }),
    );
    for (const name of [
      "Connections",
      "Access and limits",
      "Data and recovery",
    ]) {
      await user.click(links.getByRole("button", { name }));
      expect(document.activeElement).toBe(screen.getByRole("group", { name }));
    }
    await user.click(
      screen.getByRole("button", {
        name: /Configure Claude API and local providers/,
      }),
    );
    expect(document.activeElement).toBe(
      screen.getByRole("group", { name: "Connections" }),
    );
    expect(
      requests.some((r) =>
        ["provider-models", "supervise", "mcp-echo", "team-call"].includes(
          r.action,
        ),
      ),
    ).toBe(false);
  });
  it("clears obsolete preview decisions when permissions change", async () => {
    const { user } = fixture(["demo"]);
    await user.click(
      await screen.findByRole("button", { name: /Review calendar/ }),
    );
    const preview = await screen.findByRole("button", {
      name: /Preview · demo/,
    });
    await user.click(preview);
    expect(await screen.findByText("Demo input")).toBeTruthy();
    const fault = faultFixture("denied");
    vi.mocked(invoke).mockRejectedValueOnce(fault);
    await user.click(preview);
    expect(await screen.findByText(fault.message)).toBeTruthy();
    expect(screen.getByText(fault.correlation)).toBeTruthy();
    expect(screen.queryByText("Run now")).toBeNull();
    await user.click(preview);
    expect(await screen.findByText("Demo input")).toBeTruthy();
    expect(screen.queryByText(fault.message)).toBeNull();
    expect(screen.queryByText(fault.correlation)).toBeNull();
  });
  it("builds a parallel workflow and focuses the selected graph card", async () => {
    const { user, requests, s } = fixture(["demo"]);
    // The local engine always creates the owner. The editor must show
    // the actual selected actor for each branch before submission.
    s.agents.unshift({
      ...agentFixture("owner"),
      kind: "human",
      name: "Local owner",
      manager: "",
      role: "Owner",
    });
    await user.click(await screen.findByRole("button", { name: "Workflows" }));
    await user.click(screen.getByRole("button", { name: "New workflow" }));
    const dialog = within(screen.getByRole("dialog"));
    await user.type(dialog.getByLabelText(/^Name/), "Review");
    await user.type(dialog.getByLabelText("Title"), "Design");
    await user.click(dialog.getByRole("button", { name: "Add step" }));
    const second = dialog.getByRole("group", { name: "s2" });
    expect(within(second).getByDisplayValue("owner")).toBeTruthy();
    await user.selectOptions(within(second).getByLabelText("Agent"), "cpo");
    await user.type(within(second).getByLabelText("Title"), "Research");
    await user.click(within(second).getByLabelText("s1"));
    const graph = within(dialog.getByRole("region", { name: "Workflow map" }));
    await user.click(graph.getByRole("button", { name: /Research/ }));
    expect(document.activeElement).toBe(second);
    await user.click(dialog.getByRole("button", { name: "Save" }));
    const args = requests.find((r) => r.action === "flow_create")?.args;
    expect(args).toMatchObject({ name: "Review" });
    if (!args || !("steps" in args) || typeof args.steps !== "string")
      throw Error("missing steps");
    expect(JSON.parse(args.steps)).toMatchObject([
      { title: "Design", actor: "owner", after: [] },
      { title: "Research", actor: "cpo", after: [] },
    ]);
  });
  it("sends a versioned agent restriction without changing workspace policy", async () => {
    const { s, user, requests } = fixture(["demo"]);
    Object.assign(s, {
      policy: {
        version: 7,
        mode: "manual",
        capabilities: ["Scheduled runs"],
        restrictions: [],
      },
    });
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await user.selectOptions(await screen.findByLabelText("Scope"), "agent");
    await user.click(screen.getByLabelText("Scheduled runs"));
    expect(requests.find((r) => r.action === "permission")).toEqual({
      workspace: "demo",
      action: "permission",
      args: {
        scope: "agent",
        id: "cpo",
        capability: "Scheduled runs",
        allow: "false",
        version: "7",
      },
    });
  });
  it("opens the prepared Codex request without launching login, previewing a send or sending automatically", async () => {
    const { user, requests } = fixture(["demo"], "codex");
    await user.click(
      await screen.findByRole("button", { name: /Review calendar/ }),
    );
    await user.click(
      await screen.findByRole("button", {
        name: /Preview · Codex CLI · ChatGPT/,
      }),
    );
    expect(await screen.findByText(/Run now prepares a request/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Run now" }));
    expect(
      await screen.findByRole("button", { name: "Preview Codex request" }),
    ).toBeTruthy();
    const review = within(screen.getByRole("dialog"));
    expect(review.getByText("Awaiting send approval")).toBeTruthy();
    expect(review.queryByText("Manual")).toBeNull();
    expect(review.queryByText("Submit result")).toBeNull();
    expect(requests.find((r) => r.action === "start")?.args).toMatchObject({
      runtime: "codex",
      plan: "test-digest",
      agent: "cpo",
      task: "DEMO-1",
    });
    expect(
      requests.filter(
        (r) =>
          r.action.startsWith("codex-") || r.action.startsWith("supervise"),
      ),
    ).toEqual([]);
  });
  it("creates the offline demo, previews before starting and binds review to the displayed fingerprint", async () => {
    const { user, requests } = fixture();
    await user.click(
      await screen.findByRole("button", { name: "Create workspace" }),
    );
    await user.click(
      await screen.findByRole("button", { name: /Review calendar/ }),
    );
    await user.click(
      await screen.findByRole("button", { name: /Preview · demo/ }),
    );
    expect(await screen.findByText("Demo input")).toBeTruthy();
    expect(requests.some((r) => r.action === "start")).toBe(false);
    await user.click(screen.getByRole("button", { name: "Run now" }));
    await user.click(
      await screen.findByRole("button", { name: /DEMO-1 · cpo/ }),
    );
    const review = within(screen.getByRole("dialog"));
    expect(
      review.getByText("A reviewable draft", { selector: "pre" }),
    ).toBeTruthy();
    await user.click(review.getByRole("button", { name: "Approve" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(requests.find((r) => r.action === "start")?.args).toMatchObject({
      key: expect.any(String),
      task: "DEMO-1",
      agent: "cpo",
      runtime: "demo",
    });
    expect(requests.find((r) => r.action === "decide")).toEqual({
      workspace: "demo",
      action: "decide",
      args: { id: "draft-1", decision: "approved", fingerprint: "abc123" },
    });
  });
  it("clears search and prior rows on workspace switch", async () => {
    const { user } = fixture(["demo", "other"]);
    await screen.findByText("Review calendar");
    await user.keyboard("{Control>}k{/Control}calendar");
    expect((screen.getByRole("searchbox") as HTMLInputElement).value).toBe(
      "calendar",
    );
    await user.selectOptions(screen.getByLabelText("Workspace"), "other");
    await screen.findByRole("heading", { name: "Today" });
    expect(screen.queryByText("Review calendar")).toBeNull();
    expect((screen.getByRole("searchbox") as HTMLInputElement).value).toBe("");
  });
  it("localizes setup without creating a workspace", async () => {
    const { user, requests } = fixture();
    await user.selectOptions(await screen.findByLabelText("Language"), "de");
    expect(await screen.findByText("by Corely")).toBeTruthy();
    expect(screen.getByText("Vorlage wählen")).toBeTruthy();
    expect(screen.getByText(/Eine Open-Source-Plattform/)).toBeTruthy();
    await user.selectOptions(screen.getByLabelText("Sprache"), "vi");
    expect(screen.getByText("Chọn mẫu bắt đầu")).toBeTruthy();
    expect(screen.getByText(/Nền tảng mã nguồn mở/)).toBeTruthy();
    expect(requests.some((r) => r.action === "init")).toBe(false);
  });
  it("scales text, remembers appearance and moves keyboard focus to the selected page", async () => {
    const { user } = fixture(["demo"]);
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await user.selectOptions(
      await screen.findByLabelText("Theme"),
      "High contrast",
    );
    await user.selectOptions(screen.getByLabelText("Text size"), "200");
    expect(document.documentElement.dataset.theme).toBe("High contrast");
    expect(document.documentElement.dataset.size).toBe("200");
    await user.keyboard("{Alt>}3{/Alt}");
    await screen.findByRole("heading", { name: "Inbox" });
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("main")),
    );
    expect(localStorage.getItem("size")).toBe("200");
  });
  it("only sends content-free alerts after opting in and forgets the preference on workspace change", async () => {
    const sent = vi.fn();
    const ask = vi.fn().mockResolvedValue("granted");
    class TestNotification {
      static permission = "default";
      static requestPermission = async () => {
        TestNotification.permission = await ask();
        return TestNotification.permission;
      };
      constructor(title: string, options: NotificationOptions) {
        sent(title, options);
      }
      close() {}
    }
    vi.stubGlobal("Notification", TestNotification);
    const { user, s, run } = fixture(["sensitive", "other"]);
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    expect(ask).not.toHaveBeenCalled();
    await user.click(await screen.findByLabelText("Desktop notifications"));
    await waitFor(() => expect(ask).toHaveBeenCalledTimes(1));
    expect(sent).not.toHaveBeenCalled();
    s.board.flows = [readyFlow()];
    s.board.flows[0].blocked = "workflow evidence changed, cancel and recreate";
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(sent).not.toHaveBeenCalled();
    s.runs.push(run);
    await user.click(screen.getByRole("button", { name: "Retry" }));
    await waitFor(() =>
      expect(sent).toHaveBeenCalledWith("Agent Desk", {
        body: "Your inbox needs attention.",
        tag: "agentdesk-inbox",
        silent: true,
      }),
    );
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(sent).toHaveBeenCalledTimes(1);
    await user.selectOptions(screen.getByLabelText("Workspace"), "other");
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    expect(
      (
        (await screen.findByLabelText(
          "Desktop notifications",
        )) as HTMLInputElement
      ).checked,
    ).toBe(false);
  });
  it("brings approval gates and protected team drafts into the inbox without allowing local approval", async () => {
    const { user, s } = fixture(["demo"]);
    s.board.posts = [
      {
        id: "p1",
        title: "A release announcement",
        destination: "manual",
        copy: "Draft",
        evidence: "check",
        live: "v1",
        receipt: "",
        status: "pending",
        fingerprint: "digest",
        revision: 2,
        expires: 9999999999,
        qualified: null,
        prepared_minutes: null,
        review_minutes: null,
        corrections: null,
        measurements: [],
        decided: null,
        delivered: null,
        submitted: 1,
        history: [],
        team: {
          submitted_at: 1,
          confirmed_at: 2,
          confirmed_by: "h1",
          submitted_by: "h2",
          edited_by: "h3",
          recorded_by: "",
          withdrawn: false,
        },
        revisions: [
          {
            revision: 1,
            copy: "Initial draft",
            team: null,
            destination: "manual",
            live: "",
            expires: 0,
            fingerprint: "",
          },
        ],
      },
    ];
    s.board.flows = [readyFlow()];
    s.board.flows.push({
      ...s.board.flows[0],
      id: "stale",
      name: "Blocked workflow",
      blocked: "workflow evidence changed, cancel and recreate",
    });
    await user.click(await screen.findByRole("button", { name: /^Inbox 2/ }));
    expect(screen.getByText(/Acceptance gate/)).toBeTruthy();
    expect(screen.queryByText(/Blocked workflow/)).toBeNull();
    await user.click(screen.getByText(/A release announcement/));
    const details = within(screen.getByRole("dialog"));
    expect(
      details.getByText("Team review is read only on this device."),
    ).toBeTruthy();
    expect(details.queryByRole("button", { name: "Approve" })).toBeNull();
    await user.click(details.getByText("Compare revisions"));
    await user.click(details.getByText("v1 → v2"));
    expect(details.getByText(/- Initial draft/)).toBeTruthy();
  });
});
