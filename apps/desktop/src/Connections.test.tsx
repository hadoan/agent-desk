import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { Connections, Supervise } from "./Connections";
import type { Snapshot } from "./api";
import type { Run } from "./generated";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.setConfig({ testTimeout: 30000 });
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});
const s = {
  agents: [
    { id: "editor", kind: "agent", runtime: "manual", status: "active" },
  ],
  connections: { editor: { provider: "wasm-v1", model: "ab" } },
} as unknown as Snapshot;
const schedule = {
  id: "morning",
  agent: "editor",
  task: "T1",
  enabled: true,
  time: "09:00",
  zone: "Europe/Berlin",
  rule: "daily",
  revision: 1,
};
const due = Math.floor(Date.now() / 1000) + 3600;
const slot = {
  input: "Exact scheduled draft input",
  provider: "wasm-v1",
  tools: [],
  runs: 1,
  model: "ab",
  agent: schedule.agent,
  task: schedule.task,
  due,
  expires: String(due - 3300),
  fingerprint: "slot-proof",
};
const file = () =>
  Object.assign(new File(["x"], "draft.wasm"), {
    arrayBuffer: async () => new Uint8Array([12]).buffer,
  });
function slotFixture() {
  const user = userEvent.setup();
  const save = vi.fn().mockResolvedValue(undefined);
  const setup = (extra: Partial<Snapshot> = {}) => (
    <Connections
      s={{ ...s, schedules: [schedule], ...extra }}
      workspace="one"
      save={save}
    />
  );
  const mounted = render(setup());
  const update = (extra: Partial<Snapshot>) => mounted.rerender(setup(extra));
  return { user, save, update };
}
it("offers only enabled explicit-task schedules bound to a Manual agent and restricted module", () => {
  const { update } = slotFixture();
  expect(screen.getByText("Preview next start")).toBeTruthy();
  update({
    schedules: [
      { ...schedule, enabled: false },
      { ...schedule, id: "automatic", task: "" },
    ],
  });
  expect(screen.queryByText("Preview next start")).toBeNull();
  update({ agents: [{ ...s.agents[0], runtime: "demo" }] });
  expect(screen.queryByText("Preview next start")).toBeNull();
  update({ paused: true });
  expect(screen.queryByText("Preview next start")).toBeNull();
  update({ connections: { editor: { provider: "ollama", model: "local" } } });
  expect(screen.queryByText("Preview next start")).toBeNull();
  expect(invoke).not.toHaveBeenCalled();
});
it.each([{ provider: "ollama" }, { runs: 2 }, { tools: ["write"] }])(
  "refuses a preview that expands module authority %o",
  async (changes) => {
    const { user, save } = slotFixture();
    vi.mocked(invoke).mockResolvedValueOnce({ ...slot, ...changes });
    await user.click(screen.getByText("Preview next start"));
    expect(screen.getByRole("alert").textContent).toContain("changed");
    expect(screen.queryByLabelText(/Reviewed .wasm/)).toBeNull();
    expect(save).not.toHaveBeenCalled();
  },
);
it("checks the selected module, previews the exact slot and requires a separate single-use confirmation", async () => {
  const { user, save } = slotFixture();
  vi.mocked(invoke).mockResolvedValueOnce(slot);
  const digest = vi
    .fn()
    .mockResolvedValueOnce(new Uint8Array([0]))
    .mockResolvedValueOnce(new Uint8Array([171]));
  vi.stubGlobal("crypto", { subtle: { digest } });
  await user.click(screen.getByText("Preview next start"));
  expect(invoke).toHaveBeenCalledWith("desk", {
    workspace: "one",
    action: "local-slot-preview",
    args: { id: schedule.id },
  });
  expect(screen.getByText(slot.input)).toBeTruthy();
  expect(screen.getByText(/slot-proof/)).toBeTruthy();
  expect(
    screen.getByText(new RegExp(new Date(due * 1000).toISOString())),
  ).toBeTruthy();
  const picker = screen.getByLabelText(/Reviewed .wasm/);
  await user.upload(picker, file());
  expect(screen.queryByText("Allow next start only")).toBeNull();
  await user.upload(picker, file());
  await user.click(await screen.findByText("Allow next start only"));
  expect(save).not.toHaveBeenCalled();
  await user.click(screen.getByText("Confirm"));
  expect(save).toHaveBeenCalledExactlyOnceWith("local-slot-grant", {
    id: schedule.id,
    module: "0c",
    fingerprint: slot.fingerprint,
    expires: slot.expires,
    confirm: "allow-next-slot",
  });
  expect(screen.queryByText(slot.input)).toBeNull();
  expect(invoke).toHaveBeenCalledTimes(1);
});
it("clears preview on schedule revision changes, and blocks mismatched or expired plans", async () => {
  const { user, save, update } = slotFixture();
  vi.mocked(invoke)
    .mockResolvedValueOnce(slot)
    .mockResolvedValueOnce({ ...slot, model: "changed" })
    .mockResolvedValueOnce({ ...slot, expires: "1" });
  await user.click(screen.getByText("Preview next start"));
  expect(screen.getByText(slot.input)).toBeTruthy();
  update({ schedules: [{ ...schedule, revision: 2 }] });
  expect(screen.queryByText(slot.input)).toBeNull();
  await user.click(screen.getByText("Preview next start"));
  expect(screen.getByRole("alert").textContent).toContain("changed");
  await user.click(screen.getByText("Preview next start"));
  expect(screen.getByRole("alert").textContent).toContain("expired");
  expect(screen.queryByLabelText(/Reviewed .wasm/)).toBeNull();
  expect(save).not.toHaveBeenCalled();
});
it("displays and revokes an existing grant even if the schedule is no longer available", async () => {
  const { user, save, update } = slotFixture();
  update({
    schedules: [],
    connections: {},
    localGrants: { morning: { agent: "editor", model: "ab", due } },
  });
  expect(screen.getByText("Authorized once · morning · editor")).toBeTruthy();
  expect(screen.queryByText("Preview next start")).toBeNull();
  await user.click(screen.getByText("Revoke"));
  expect(save).toHaveBeenCalledExactlyOnceWith("local-slot-revoke", {
    id: "morning",
  });
  expect(invoke).not.toHaveBeenCalled();
});
it("pins a local provider without discovering endpoints", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  render(<Connections save={save} workspace="one" s={s} />);
  await user.selectOptions(screen.getAllByRole("combobox")[0], "wasm-v1");
  expect(screen.queryByText("List models")).toBeNull();
  expect(screen.getByLabelText(/Module SHA-256/)).toBeTruthy();
  expect(invoke).not.toHaveBeenCalled();
});
it("requires a matching module and separate confirmation after preview", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  vi.mocked(invoke).mockResolvedValue({
    provider: "wasm-v1",
    model: "ab",
    fingerprint: "once",
    expires: slot.expires,
    destination: "local / WebAssembly draft v1 / no host imports",
    tools: [],
    input: "Approved input",
    cost: "no provider fee",
  });
  vi.stubGlobal("crypto", {
    subtle: {
      digest: vi
        .fn()
        .mockResolvedValueOnce(new Uint8Array([0]))
        .mockResolvedValue(new Uint8Array([171])),
    },
  });
  render(
    <Supervise
      save={save}
      workspace="one"
      s={s}
      r={
        {
          agent: "editor",
          status: "manual",
          id: "r",
          input: "Approved input",
        } as Run
      }
    />,
  );
  await user.click(screen.getByText("Supervised drafting"));
  await user.click(screen.getByText("Preview"));
  const field = await screen.findByLabelText(/Reviewed .wasm/);
  await user.upload(field, file());
  expect(await screen.findByText(/differs from/)).toBeTruthy();
  expect(screen.queryByText("Run once locally")).toBeNull();
  await user.upload(field, file());
  await user.click(await screen.findByText("Run once locally"));
  expect(save).not.toHaveBeenCalled();
  await user.click(screen.getByText("Confirm"));
  expect(save).toHaveBeenCalledWith("supervise", {
    id: "r",
    module: "0c",
    confirm: "send-once",
    expires: slot.expires,
    fingerprint: "once",
  });
});

it("requires a separate decision for an administrator-provisioned native draft", async () => {
  const user = userEvent.setup(),
    save = vi.fn();
  const state = {
    ...s,
    connections: { editor: { provider: "native-v1", model: "ab" } },
  };
  vi.mocked(invoke).mockResolvedValue({
    provider: "native-v1",
    model: "ab",
    fingerprint: "native-proof",
    expires: slot.expires,
    destination: "local / Windows LPAC / pinned stdio v1",
    tools: [],
    input: "Approved input",
    cost: "unknown",
  });
  render(
    <Supervise
      save={save}
      workspace="one"
      s={state}
      r={
        {
          agent: "editor",
          status: "manual",
          id: "r",
          input: "Approved input",
        } as Run
      }
    />,
  );
  await user.click(screen.getByText("Supervised drafting"));
  await user.click(screen.getByText("Preview"));
  await user.click(await screen.findByText("Run once locally"));
  expect(save).not.toHaveBeenCalled();
  await user.click(screen.getByText("Confirm"));
  expect(save).toHaveBeenCalledWith("supervise", {
    id: "r",
    confirm: "send-once",
    expires: slot.expires,
    fingerprint: "native-proof",
  });
});
