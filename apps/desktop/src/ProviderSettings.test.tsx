import { emptySnapshot, manualRun } from "./fixtures";
import { afterEach, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { Locale } from "./i18n";
import { Connections, Supervise } from "./Connections";
import { Spending } from "./Spending";
import { costFor, runtimeOf } from "./usage";
import type { Snapshot, SpendTotals } from "./api";
import type { Run } from "./generated";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.setConfig({ testTimeout: 30000 });
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});
const agent = {
  id: "local",
  kind: "agent",
  runtime: "manual",
  status: "active",
  name: "Editor",
  role: "test",
  department: "",
  goal: "",
  manager: "owner",
  skill: "brief",
};
const state: Snapshot = {
  ...emptySnapshot(),
  agents: [agent, { ...agent, id: "other", status: "paused" }],
  tasks: [],
  runs: [],
  notes: [],
  skills: [],
  events: [],
  messages: [],
  schedules: [],
  paused: false,
  used: 0,
  limit: 10,
};
const pin = "a".repeat(64);
const run: Run = {
  ...manualRun(agent.id),
  input: "Only this input",
  attempt: 2,
};
const preview = {
  provider: "native-v1",
  model: pin,
  tools: [],
  input: run.input,
  destination: "local / Windows LPAC / pinned stdio v1",
  fingerprint: "approved",
  expires: String(Math.floor(Date.now() / 1000) + 300),
  cost: "unknown",
};
const native = { provider: preview.provider, model: pin, revision: "1" };
const configured = { ...state, connections: { local: native } };
const base: SpendTotals = {
  monthly: "9007199254740993123",
  held: "120",
  spent: null,
  known: "0",
  unknown: "1",
  paused: false,
  alert: false,
  alert_percent: 80,
  remaining: "9007199254740993003",
  per_run: "1000",
  exceeded_bound: false,
};

it.each([
  ["native-v1", "Executable SHA-256", "pin-native"],
  ["wasm-v1", "Module SHA-256", "pin-local"],
])(
  "requires a reviewed lowercase pin and explicit confirmation for %s",
  async (provider, label, confirmation) => {
    const save = vi.fn(),
      user = userEvent.setup();
    render(<Connections s={state} workspace="sample" save={save} />);
    expect(screen.getByText("Choose a provider")).toBeTruthy();
    await user.selectOptions(screen.getByLabelText("Runtime"), provider);
    expect(screen.queryByText("List models")).toBeNull();
    expect(screen.queryByText(/Editor · other/)).toBeNull();
    await user.selectOptions(screen.getByLabelText(/^Agent/), agent.id);
    const input = screen.getByLabelText(new RegExp(label));
    fireEvent.change(input, { target: { value: "A".repeat(64) } });
    expect(screen.getByRole("alert").textContent).toContain("Invalid SHA-256");
    await user.click(screen.getByText("Review connection"));
    expect(screen.queryByText("Confirm")).toBeNull();
    fireEvent.change(input, { target: { value: pin } });
    if (provider === "native-v1")
      expect(screen.getByText("native-sample-" + pin + ".exe")).toBeTruthy();
    await user.click(screen.getByText("Review connection"));
    expect(save).not.toHaveBeenCalled();
    await user.click(screen.getByText("Confirm"));
    expect(save).toHaveBeenCalledExactlyOnceWith("connect", {
      agent: agent.id,
      provider,
      model: pin,
      confirm: confirmation,
    });
    expect(invoke).not.toHaveBeenCalled();
  },
);
it("clears native confirmation when the registered connection changes and refuses expired previews", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  vi.mocked(invoke)
    .mockResolvedValueOnce(preview)
    .mockResolvedValueOnce({ ...preview, expires: "1" });
  const { rerender } = render(
    <Supervise s={configured} workspace="sample" save={save} r={run} />,
  );
  await user.click(screen.getByText("Supervised drafting"));
  await user.click(screen.getByText("Preview"));
  expect(screen.getByText(run.input)).toBeTruthy();
  await user.click(screen.getByText("Run once locally"));
  expect(screen.getByText("Confirm")).toBeTruthy();
  rerender(
    <Supervise
      s={{
        ...configured,
        connections: { local: { ...native, revision: "2" } },
      }}
      workspace="sample"
      save={save}
      r={run}
    />,
  );
  expect(screen.queryByText("Confirm")).toBeNull();
  await user.click(screen.getByText("Supervised drafting"));
  await user.click(screen.getByText("Preview"));
  expect(screen.getByRole("alert").textContent).toContain("expired");
  expect(save).not.toHaveBeenCalled();
});
it("shows the recorded wasm fee after the agent switches to a native provider", () => {
  const tx = {
    provider: "wasm-v1",
    model: pin,
    scheduled: false,
    at: 1,
    destination: "local",
    fingerprint: "f",
    outcome: "draft",
    received_bytes: 0,
  };
  const s = { ...configured, transmissions: { r: tx } };
  render(<Supervise s={s} workspace="sample" save={vi.fn()} r={run} />);
  expect(screen.getByText("No provider fee")).toBeTruthy();
  expect(runtimeOf(s, run)).toBe("wasm-v1");
  expect(costFor((x) => x, "native-v1 / example")).toBe("Cost unknown");
  expect(costFor((x) => x, "ollama")).toBe("Cost unknown");
  expect(costFor((x) => x, "demo-cli")).toBe("No provider fee");
  expect(costFor((x) => x, "wasm-v1 / example")).toBe("No provider fee");
  expect(costFor((x) => x, "manual")).toBe("Manual handoff");
});
it("keeps an unknown total distinct from zero and preserves large minor-unit balances", () => {
  const s: Snapshot = {
    ...state,
    spend: {
      configured: true,
      paused: false,
      roles: {},
      workspace: base,
      currency: "EUR",
      month: "2026-12",
    },
  };
  render(<Spending s={s} save={vi.fn()} />);
  expect(screen.getByText("Unknown")).toBeTruthy();
  expect(screen.getByText(/90,071,992,547,409,931\.23/)).toBeTruthy();
  expect(screen.getByText(/EUR\s+0\.00/)).toBeTruthy();
  expect(screen.getByText(/EUR\s+1\.20/)).toBeTruthy();
});
it("localizes native setup and restricted module destinations in German and Vietnamese", async () => {
  const user = userEvent.setup();
  const renderApp = (language: "de" | "vi") => (
    <Locale.Provider value={language}>
      <Connections s={state} workspace="sample" save={vi.fn()} />
    </Locale.Provider>
  );
  const { rerender } = render(renderApp("de"));
  await user.selectOptions(screen.getByLabelText("Laufzeit"), "native-v1");
  expect(screen.getByLabelText(/SHA-256 der Programmdatei/)).toBeTruthy();
  expect(screen.getByText(/Nur beaufsichtigte Läufe/)).toBeTruthy();
  rerender(renderApp("vi"));
  await user.selectOptions(screen.getByLabelText("Môi trường chạy"), "wasm-v1");
  expect(screen.getByLabelText(/SHA-256 của mô-đun/)).toBeTruthy();
  expect(screen.getByText(/Không mất phí nhà cung cấp/)).toBeTruthy();
  expect(invoke).not.toHaveBeenCalled();
});
