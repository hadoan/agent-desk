import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  configure,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { App } from "./App";
import type { Request, Run } from "./generated";
import type { Snapshot } from "./api";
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
  vi.resetAllMocks();
  localStorage.clear();
});
function fixture(spaces: string[] = []) {
  const requests: Request[] = [];
  const s: Snapshot = {
    agents: [
      {
        id: "cpo",
        name: "Product",
        manager: "owner",
        role: "CPO",
        goal: "Design",
        runtime: "demo",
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
    board: { flows: [], posts: [] },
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
  vi.mocked(invoke).mockImplementation(async (cmd, params) => {
    expect(cmd).toBe("desk");
    const r = params as Request;
    requests.push(r);
    switch (r.action) {
      case "workspaces":
        return [...spaces];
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
        return { input: "Demo input", runtime: "demo", plan: "test-digest" };
      case "start":
        s.runs = [run];
        return { id: run.id };
      case "decide":
        run.decision = "approved";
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
  return { requests, user: userEvent.setup() };
}
describe("desktop actions", () => {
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
    expect(screen.getByText("Vorlage wählen")).toBeTruthy();
    await user.selectOptions(screen.getByLabelText("Sprache"), "vi");
    expect(screen.getByText("Chọn mẫu bắt đầu")).toBeTruthy();
    expect(requests.some((r) => r.action === "init")).toBe(false);
  });
});
