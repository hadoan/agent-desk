import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Editor } from "./Editor";
import {
  agentFixture,
  emptySnapshot,
  manualRun,
  taskFixture,
} from "./fixtures";
import type { Panel } from "./navigation";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});
const member = {
  ...agentFixture("reviewer"),
  skill: "alpha",
  skills: ["alpha", "beta"],
};
const task = taskFixture("T", "Check the proposed change", member.id);
const run = {
  ...manualRun(member.id),
  skill_pins: { alpha: "sha1", beta: "sha2" },
};
function show(panel: Panel) {
  const save = vi.fn();
  const s = {
    ...emptySnapshot(),
    agents: [member],
    tasks: [task],
    runs: [run],
    skills: ["alpha", "beta", "gamma", "pending"].map((id, i) => ({
      id,
      name: id,
      text: "",
      description: "",
      path: "",
      digest: "sha" + (i + 1),
      reviewed: id !== "pending",
    })),
  };
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Editor
        workspace="sandbox"
        save={save}
        open={vi.fn()}
        s={s}
        panel={panel}
      />
    </QueryClientProvider>,
  );
  return save;
}
it("edits a reviewed assignment without losing the other skills", () => {
  const save = show({ kind: "agent", record: member });
  expect(screen.queryByRole("checkbox", { name: "pending" })).toBeNull();
  fireEvent.click(screen.getByRole("checkbox", { name: "beta" }));
  fireEvent.click(screen.getByRole("checkbox", { name: "gamma" }));
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(save).toHaveBeenCalledWith(
    "agent",
    expect.objectContaining({ skills: '["alpha","gamma"]' }),
  );
});
it("offers all skills by default and requires a fresh preview for a subset", async () => {
  vi.mocked(invoke).mockResolvedValue({
    input: "inspect",
    runtime: "manual",
    plan: "pin",
  });
  const save = show({ kind: "work", record: task });
  fireEvent.click(screen.getByRole("button", { name: /Preview/ }));
  await screen.findByRole("button", { name: /Run now/ });
  const first = vi
    .mocked(invoke)
    .mock.calls.find(([, q]) => q && "action" in q && q.action === "preview");
  expect(first?.[1]).toMatchObject({
    args: expect.not.objectContaining({ skills: expect.anything() }),
  });
  fireEvent.click(screen.getByText(/Agent chooses/));
  fireEvent.click(screen.getByRole("checkbox", { name: "beta" }));
  expect(screen.queryByRole("button", { name: /Run now/ })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: /Preview/ }));
  fireEvent.click(await screen.findByRole("button", { name: /Run now/ }));
  expect(save).toHaveBeenCalledWith(
    "start",
    expect.objectContaining({ skills: '["beta"]', plan: "pin" }),
  );
});
it("only reports methods available to the original handoff", () => {
  const save = show({ kind: "run", record: run });
  expect(screen.queryByRole("checkbox", { name: "gamma" })).toBeNull();
  fireEvent.click(screen.getByRole("checkbox", { name: "beta" }));
  fireEvent.change(screen.getByLabelText(/^Result/), {
    target: { value: "reviewed" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Submit result" }));
  expect(save).toHaveBeenCalledWith("result", {
    id: run.id,
    text: "reviewed",
    skills: '["beta"]',
  });
});
