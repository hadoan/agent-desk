import { afterEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { CodexProvider } from "./CodexProvider";
import { Editor } from "./Editor";
import { Supervise } from "./Connections";
import { decisions } from "./Brief";
import { Locale } from "./i18n";
import { agentFixture, emptySnapshot, manualRun } from "./fixtures";
import { costFor, runStatus } from "./usage";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const ipc = vi.mocked(invoke);
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  vi.unstubAllGlobals();
});
const pin = "a".repeat(64);
const ready = {
  available: true,
  authenticated: true,
  version: "fixture",
  path: "X:\fixture\codex.exe",
  sha256: pin,
  login_command: "",
};
const agent = { ...agentFixture("editor"), runtime: "demo" };
const state = {
  ...emptySnapshot(),
  agents: [
    agent,
    { ...agentFixture("owner"), kind: "human" },
    { ...agentFixture("paused"), status: "paused" },
  ],
};
const connection = {
  provider: "codex",
  revision: "binding",
  model: "default",
  sha256: pin,
};
const configured = {
  ...state,
  agents: [{ ...agent, runtime: "codex" }],
  connections: { editor: connection },
};
const run = { ...manualRun(agent.id), runtime: "codex" };
const button = (name: string) => screen.getByRole("button", { name });

it("requires explicit check, sign-in, recheck and confirmation before binding an agent", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  const command = "simulated sign-in command";
  ipc
    .mockResolvedValueOnce({
      ...ready,
      authenticated: false,
      login_command: command,
    })
    .mockResolvedValueOnce({ ok: true })
    .mockResolvedValueOnce(ready);
  render(<CodexProvider s={state} workspace="sample" save={save} />);
  expect(ipc).not.toHaveBeenCalled();
  const agents = screen.getByLabelText("Codex agent");
  expect(within(agents).getAllByRole("option")).toHaveLength(2);
  await user.selectOptions(agents, "editor");
  await user.click(button("Check Codex CLI"));
  expect(ipc).toHaveBeenCalledExactlyOnceWith("desk", {
    workspace: "sample",
    action: "codex-status",
    args: {},
  });
  await user.click(screen.getByText("Sign in manually with PowerShell"));
  await user.click(button("Copy sign-in command"));
  expect(await navigator.clipboard.readText()).toBe(command);
  expect(ipc).toHaveBeenCalledTimes(1);
  await user.click(button("Sign in with ChatGPT"));
  expect(ipc).toHaveBeenLastCalledWith("desk", {
    workspace: "sample",
    action: "codex-login",
    args: { sha256: pin, confirm: "sign-in" },
  });
  expect(screen.getByText(/Complete sign-in/)).toBeTruthy();
  expect((button("Review connection") as HTMLButtonElement).disabled).toBe(
    true,
  );
  await user.click(button("Check again"));
  expect(screen.getByText("Signed in with ChatGPT")).toBeTruthy();
  expect(screen.queryByText(command)).toBeNull();
  const model = screen.getByLabelText("Codex model");
  fireEvent.change(model, { target: { value: "sk-invalid" } });
  expect((button("Review connection") as HTMLButtonElement).disabled).toBe(
    true,
  );
  fireEvent.change(model, { target: { value: "" } });
  await user.click(button("Review connection"));
  expect(save).not.toHaveBeenCalled();
  await user.click(button("Confirm"));
  expect(save).toHaveBeenCalledExactlyOnceWith("codex-connect", {
    agent: "editor",
    model: "default",
    sha256: pin,
  });
});

it("withdraws an old confirmation when a status check no longer finds the CLI", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  ipc
    .mockResolvedValueOnce(ready)
    .mockResolvedValueOnce({
      available: false,
      authenticated: false,
      path: "",
      login_command: "",
      version: "",
      sha256: "",
    });
  render(<CodexProvider s={state} workspace="sample" save={save} />);
  await user.selectOptions(screen.getByLabelText("Codex agent"), "editor");
  await user.click(button("Check Codex CLI"));
  await user.click(button("Review connection"));
  expect(button("Confirm")).toBeTruthy();
  await user.click(button("Check again"));
  expect(screen.queryByText("Confirm")).toBeNull();
  expect(screen.getByText(/Microsoft Store/)).toBeTruthy();
  expect(screen.queryByText(ready.path)).toBeNull();
  expect(save).not.toHaveBeenCalled();
});

it("keeps disconnection explicit and independent of ChatGPT sign-in", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  render(<CodexProvider s={configured} workspace="sample" save={save} />);
  await user.click(screen.getByText("Disconnect · editor"));
  await user.click(button("Disconnect"));
  expect(save).not.toHaveBeenCalled();
  await user.click(button("Confirm"));
  expect(save).toHaveBeenCalledExactlyOnceWith("disconnect", {
    agent: "editor",
  });
  expect(ipc).not.toHaveBeenCalled();
});

it("requires a checked executable and model when selecting Codex in the agent editor", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  ipc.mockResolvedValueOnce(ready);
  render(
    <Editor
      workspace="sample"
      open={vi.fn()}
      save={save}
      s={state}
      panel={{ kind: "agent", record: agent }}
    />,
  );
  await user.selectOptions(screen.getByLabelText(/^Runtime/), "codex");
  expect(ipc).not.toHaveBeenCalled();
  expect((button("Save") as HTMLButtonElement).disabled).toBe(true);
  await user.click(button("Check Codex CLI"));
  await user.type(screen.getByLabelText("Codex model"), "model-1.0_test");
  await user.click(button("Save"));
  expect(save).toHaveBeenCalledExactlyOnceWith(
    "agent",
    expect.objectContaining({
      runtime: "codex",
      id: agent.id,
      codex_model: "model-1.0_test",
      codex_sha256: pin,
    }),
  );
});

it("keeps existing connection fields untouched on a roster-only profile edit", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  render(
    <Editor
      workspace="sample"
      open={vi.fn()}
      save={save}
      s={{ ...state, connections: {} }}
      panel={{ kind: "agent", record: configured.agents[0] }}
    />,
  );
  expect((screen.getByLabelText(/^Runtime/) as HTMLSelectElement).value).toBe(
    "codex",
  );
  expect(screen.queryByText("Check Codex CLI")).toBeNull();
  await user.click(button("Save"));
  expect(save).toHaveBeenCalledOnce();
  expect(save.mock.calls[0][1].runtime).toBe("codex");
  expect(save.mock.calls[0][1]).not.toHaveProperty("codex_model");
  expect(save.mock.calls[0][1]).not.toHaveProperty("codex_sha256");
  expect(ipc).not.toHaveBeenCalled();
});

it("uses the reviewed Codex fingerprint exactly once and never allows manual submission", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  const expires = String(Math.floor(Date.now() / 1000) + 180);
  ipc.mockResolvedValueOnce({
    provider: "codex",
    model: "default",
    input: run.input,
    destination: "Synthetic destination",
    processing: "Synthetic processing",
    isolation: "Synthetic isolation",
    tools: [],
    fingerprint: "review",
    expires,
  });
  const s = { ...configured, runs: [run] };
  expect(decisions(s)[0].kind).toBe("Review Codex request");
  expect(runStatus(run)).toBe("Awaiting send approval");
  expect(costFor((x) => x, "codex")).toBe("ChatGPT plan limits apply");
  render(
    <Editor
      workspace="sample"
      open={vi.fn()}
      save={save}
      s={s}
      panel={{ kind: "run", record: run }}
    />,
  );
  expect(ipc).not.toHaveBeenCalled();
  expect(screen.queryByText("Submit result")).toBeNull();
  expect(screen.queryByText("No provider fee")).toBeNull();
  await user.click(button("Preview Codex request"));
  expect(ipc).toHaveBeenCalledExactlyOnceWith("desk", {
    workspace: "sample",
    action: "supervised-preview",
    args: { id: run.id },
  });
  expect(screen.getByText("Synthetic isolation")).toBeTruthy();
  expect(screen.getByText("Synthetic destination")).toBeTruthy();
  await user.click(button("Send once"));
  expect(save).not.toHaveBeenCalled();
  await user.click(button("Confirm"));
  expect(save).toHaveBeenCalledExactlyOnceWith("supervise", {
    id: run.id,
    fingerprint: "review",
    expires,
    confirm: "send-once",
  });
  expect(screen.queryByText("Send once")).toBeNull();
});

it.each([
  ["de", "Codex CLI prüfen"],
  ["vi", "Kiểm tra Codex CLI"],
] as const)("localizes the explicit status probe in %s", (locale, label) => {
  render(
    <Locale.Provider value={locale}>
      <CodexProvider workspace="sample" save={vi.fn()} s={state} />
    </Locale.Provider>,
  );
  expect(button(label)).toBeTruthy();
  expect(ipc).not.toHaveBeenCalled();
});

it("blocks unpriced sends and missing or unrelated connections", () => {
  const save = vi.fn();
  const { rerender } = render(
    <Supervise
      s={{ ...configured, spend: { paused: true, error: "limit" } }}
      save={save}
      r={run}
      workspace="sample"
    />,
  );
  expect(screen.getByText(/spending limit blocks Codex/)).toBeTruthy();
  rerender(<Supervise s={state} save={save} r={run} workspace="sample" />);
  expect(screen.getByRole("alert").textContent).toContain(
    "Codex is not connected",
  );
  rerender(
    <Supervise
      s={configured}
      save={save}
      r={{ ...run, runtime: "manual" }}
      workspace="sample"
    />,
  );
  expect(screen.queryByText("Preview Codex request")).toBeNull();
  expect(ipc).not.toHaveBeenCalled();
});
