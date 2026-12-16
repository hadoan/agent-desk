import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Workflow } from "./Planning";
import type { Snapshot } from "./api";

afterEach(cleanup);
const snapshot = {
  agents: [
    { id: "owner", status: "active" },
    { id: "cpo", status: "active" },
  ],
  tasks: [
    { id: "p1", title: "Review", owner: "cpo", status: "claimed" },
    { id: "p2", title: "Unrelated", owner: "cto", status: "claimed" },
  ],
  runs: [],
  paused: false,
} as unknown as Snapshot;

it("pins the selected actor's task and removes rule fields from human gates", async () => {
  const user = userEvent.setup();
  const save = vi.fn();
  render(<Workflow s={snapshot} save={save} />);
  await user.type(screen.getByLabelText(/^Name/), "Review");
  await user.type(screen.getByLabelText("Title"), "Task observation");
  await user.selectOptions(screen.getByLabelText("Agent"), "cpo");
  await user.selectOptions(
    screen.getByLabelText("Completion rule"),
    "task_done",
  );
  expect(screen.queryByText(/Unrelated/)).toBeNull();
  await user.selectOptions(screen.getByLabelText("Task"), "p1");
  await user.click(screen.getByRole("button", { name: "Add step" }));
  const gate = within(screen.getByRole("group", { name: "s2" }));
  await user.type(gate.getByLabelText("Title"), "Verify");
  await user.selectOptions(gate.getByLabelText("Completion rule"), "collect");
  await user.click(gate.getByLabelText("Human review"));
  expect(gate.queryByLabelText("Completion rule")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(save).toHaveBeenCalledOnce();
  expect(JSON.parse(save.mock.calls[0][1].steps)).toMatchObject([
    { actor: "cpo", automation: "task_done", task: "p1" },
    { actor: "owner", gate: true, automation: "manual", task: "", run: "" },
  ]);
});
it("offers no override for an evidence rule and hides blocked review actions", () => {
  const save = vi.fn();
  const base = {
    actor: "owner",
    title: "Source",
    gate: false,
    when: "success",
    after: [],
    status: "done",
  };
  const steps = [
    { ...base, id: "first", evidence: "old" },
    { ...base, id: "second", evidence: "new" },
    {
      ...base,
      id: "wait",
      automation: "task_done",
      task: "p1",
      status: "ready",
      evidence: "",
    },
    {
      ...base,
      id: "review",
      title: "Final gate",
      gate: true,
      status: "ready",
      evidence: "",
    },
  ];
  const flow = {
    id: "flow-1",
    name: "Evidence",
    status: "active",
    revision: 3,
    steps,
  };
  const view = render(<Workflow s={snapshot} save={save} record={flow} />);
  expect(screen.queryByRole("button", { name: "Done" })).toBeNull();
  expect(screen.getByText("Awaiting local evidence")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Approve" })).toBeTruthy();
  expect(screen.getByText(/- old \+ new/)).toBeTruthy();
  const blocked = { ...flow, blocked: "edited source" };
  view.rerender(<Workflow s={snapshot} save={save} record={blocked} />);
  expect(screen.queryByRole("button", { name: "Approve" })).toBeNull();
  expect(screen.getByRole("alert").textContent).toContain("edited source");
  expect(save).not.toHaveBeenCalled();
});
