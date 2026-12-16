import { emptySnapshot, faultFixture } from "./fixtures";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import type { Snapshot } from "./api";
import { Mcp } from "./Mcp";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.setConfig({ testTimeout: 30000 });
const ipc = vi.mocked(invoke);
const network = vi.fn(() => {
  throw Error("No network in MCP tests");
});
beforeEach(() => vi.stubGlobal("fetch", network));
afterEach(() => {
  expect(network).not.toHaveBeenCalled();
  cleanup();
  vi.resetAllMocks();
  vi.unstubAllGlobals();
});

const profile = {
  name: "fixture",
  tool: "echo",
  endpoint: "https://echo.example.invalid/mcp",
  credential_target: "AgentDesk/mcp/" + "b".repeat(64),
};
const task = {
  id: "T1",
  status: "claimed",
  owner: "dev",
  title: "Sample",
  criteria: "",
  dependencies: "",
  collaborators: "",
  branch: "",
  link: "",
  priority: "",
  due: "",
};
const member = {
  id: "dev",
  name: "Dev",
  role: "test",
  kind: "agent",
  status: "active",
  goal: "",
  manager: "owner",
  runtime: "manual",
  skill: "",
  department: "",
};
const snapshot: Snapshot = {
  ...emptySnapshot(),
  agents: [
    member,
    { ...member, id: "human", kind: "human" },
    { ...member, id: "sleep", status: "paused" },
  ],
  tasks: [
    task,
    { ...task, id: "T2", owner: "human" },
    { ...task, id: "T3", owner: "sleep" },
    { ...task, id: "T4", status: "open" },
  ],
  skills: [],
  notes: [],
  runs: [],
  messages: [],
  events: [],
  schedules: [],
  used: 0,
  limit: 10,
  paused: false,
};
const plan = {
  task: "T1",
  agent: "dev",
  name: profile.name,
  endpoint: profile.endpoint,
  tool: "echo",
  cost: "unknown",
  text: "Sample text",
  expires: String(Math.floor(Date.now() / 1000) + 120),
  fingerprint: "a".repeat(64),
};

function fixture() {
  const user = userEvent.setup();
  const mount = render(<Mcp workspace="alpha" s={snapshot} />);
  const click = async (name: string) =>
    user.click(await screen.findByRole("button", { name }, { timeout: 8000 }));
  const setup = async () => {
    ipc.mockResolvedValueOnce(profile);
    await click("Load local MCP profile");
    await user.selectOptions(screen.getByLabelText("Claimed task"), "T1");
    fireEvent.change(screen.getByLabelText("Test text"), {
      target: { value: plan.text },
    });
  };
  const preview = async (changes: Record<string, unknown> = {}) => {
    await setup();
    ipc.mockResolvedValueOnce({ ...plan, ...changes });
    await click("Preview echo");
  };
  function update(workspace: string, s: Snapshot = snapshot) {
    mount.rerender(<Mcp workspace={workspace} s={s} />);
  }
  return { user, click, setup, preview, update };
}

describe("MCP echo", () => {
  it("requires a deliberate profile read and permits only active agent claims", async () => {
    const { setup } = fixture();
    expect(ipc).not.toHaveBeenCalled();
    expect(screen.getByText(/Remote charges/)).toBeTruthy();
    await setup();
    expect(ipc).toHaveBeenCalledExactlyOnceWith("desk", {
      workspace: "alpha",
      action: "mcp-profile",
      args: {},
    });
    expect(screen.getAllByRole("option")).toHaveLength(2);
    expect(screen.getByText(profile.endpoint)).toBeTruthy();
    expect(screen.getAllByRole("textbox")).toHaveLength(1);
  });
  it("validates the UTF-8 byte limit before asking for a preview", async () => {
    const { setup, click } = fixture();
    await setup();
    const field = screen.getByLabelText("Test text");
    fireEvent.change(field, { target: { value: "ä".repeat(1025) } });
    expect(screen.getByRole("alert").textContent).toContain("2050/2048");
    await click("Preview echo");
    expect(ipc).toHaveBeenCalledTimes(1);
    const text = "ä".repeat(1024);
    fireEvent.change(field, { target: { value: text } });
    ipc.mockResolvedValueOnce({ ...plan, text });
    await click("Preview echo");
    expect(ipc).toHaveBeenLastCalledWith("desk", {
      workspace: "alpha",
      action: "mcp-preview",
      args: { text, task: "T1" },
    });
  });
  it("binds two deliberate actions to one exact payload and shows the verified receipt", async () => {
    const { user, preview, click } = fixture();
    await preview();
    expect(screen.getByText(plan.fingerprint)).toBeTruthy();
    await click("Send one echo");
    expect(ipc).toHaveBeenCalledTimes(2);
    await user.click(screen.getByRole("checkbox"));
    expect(ipc).toHaveBeenCalledTimes(2);
    ipc.mockResolvedValueOnce({ outcome: "verified", id: "receipt-7" });
    await click("Send one echo");
    expect(ipc).toHaveBeenCalledTimes(3);
    expect(ipc).toHaveBeenLastCalledWith("desk", {
      workspace: "alpha",
      action: "mcp-echo",
      args: {
        task: "T1",
        text: plan.text,
        fingerprint: plan.fingerprint,
        expires: plan.expires,
        confirm: "invoke-echo",
      },
    });
    expect(screen.getByText("Echo verified")).toBeTruthy();
    expect(screen.getByText(/receipt-7/)).toBeTruthy();
    expect(screen.queryByText("Send one echo")).toBeNull();
  });
  it("invalidates consent after an edit, release, or workspace change", async () => {
    const { user, preview, click, update } = fixture();
    await preview();
    await user.click(screen.getByRole("checkbox"));
    await user.type(screen.getByLabelText("Test text"), "!");
    expect(screen.queryByRole("checkbox")).toBeNull();
    ipc.mockResolvedValueOnce({ ...plan, text: plan.text + "!" });
    await click("Preview echo");
    expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(
      false,
    );
    update("alpha", { ...snapshot, tasks: [{ ...task, status: "open" }] });
    expect(screen.queryByText("Send one echo")).toBeNull();
    update("beta");
    expect(screen.queryByText(profile.endpoint)).toBeNull();
    expect(ipc).toHaveBeenCalledTimes(3);
  });
  it.each([
    { tool: "other" },
    { agent: "other" },
    { task: "other" },
    { name: "changed" },
    { text: "edited" },
    { endpoint: "https://different.example.invalid/mcp" },
    { expires: "1" },
    { fingerprint: "invalid" },
    { cost: "free" },
  ])("rejects a mismatched preview %o", async (changes) => {
    const { preview } = fixture();
    await preview(changes);
    expect(screen.getByRole("alert").textContent).toContain(
      "expired or changed",
    );
    expect(screen.queryByRole("checkbox")).toBeNull();
    expect(ipc).toHaveBeenCalledTimes(2);
  });
  it.each(["lost", "uncertain"])(
    "never retries a %s response or renders the underlying error",
    async (mode) => {
      const { user, preview, click, update } = fixture();
      await preview();
      await user.click(screen.getByRole("checkbox"));
      if (mode === "lost") ipc.mockRejectedValueOnce("must-not-render");
      else
        ipc.mockResolvedValueOnce({
          outcome: "uncertain",
          id: "uncertain-receipt",
        });
      await click("Send one echo");
      update("alpha");
      expect(screen.getByRole("alert").textContent).toContain(
        "Outcome uncertain",
      );
      expect(screen.queryByText(/must-not-render/)).toBeNull();
      expect(screen.queryByText(/Send one echo/)).toBeNull();
      expect(ipc).toHaveBeenCalledTimes(3);
    },
  );
  it("keeps local configuration errors actionable and rejects embedded credentials", async () => {
    const { click } = fixture();
    ipc.mockRejectedValueOnce(faultFixture("missing_profile"));
    await click("Load local MCP profile");
    expect(screen.getByRole("alert").textContent).toContain("docs/mcp.md");
    ipc.mockResolvedValueOnce({
      ...profile,
      endpoint: "https://unsafe@echo.example.invalid/mcp",
    });
    await click("Load local MCP profile");
    expect(screen.queryByText(/unsafe/)).toBeNull();
    expect(screen.queryByLabelText("Claimed task")).toBeNull();
  });
});
