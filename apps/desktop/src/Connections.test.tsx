import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { Connections, Supervise } from "./Connections";
import type { Snapshot } from "./api";
import type { Run } from "./generated";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});
const s = {
  agents: [
    { id: "editor", kind: "agent", runtime: "manual", status: "active" },
  ],
  connections: { editor: { provider: "wasm-v1", model: "ab" } },
} as unknown as Snapshot;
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
    expires: "42",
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
      r={{ agent: "editor", status: "manual", id: "r" } as Run}
    />,
  );
  await user.click(screen.getByText("Supervised drafting"));
  await user.click(screen.getByText("Preview"));
  const field = await screen.findByLabelText(/Reviewed .wasm/);
  const file = () =>
    Object.assign(new File(["x"], "draft.wasm"), {
      arrayBuffer: async () => new Uint8Array([12]).buffer,
    });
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
    expires: "42",
    fingerprint: "once",
  });
});
