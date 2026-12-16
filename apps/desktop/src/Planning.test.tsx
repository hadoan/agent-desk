import { emptySnapshot, agentFixture, taskFixture } from "./fixtures";
import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Workflow } from "./Planning";
import { Locale } from "./i18n";
import type { Snapshot, Flow } from "./api";

afterEach(cleanup);
const snapshot: Snapshot = {
  ...emptySnapshot(),
  agents: [{ ...agentFixture("owner"), kind: "human" }, agentFixture("cpo")],
  tasks: [
    taskFixture("p1", "Review", "cpo"),
    taskFixture("p2", "Unrelated", "cto"),
  ],
};

it.each([
  [
    "de",
    "Die Nachweise haben sich geändert.",
    "Die Berechtigung für diesen Arbeitsablauf fehlt.",
  ],
  ["vi", "Bằng chứng đã thay đổi.", "Không có quyền thực hiện quy trình này."],
] as const)(
  "localizes only recognized workflow diagnostics in %s",
  (language, changed, denied) => {
    const save = vi.fn();
    const evidence = "workflow evidence changed, cancel and recreate";
    const record: Flow = {
      blocked: evidence,
      id: "flow-2",
      name: "Today",
      status: "active",
      revision: 1,
      steps: [
        {
          id: "source",
          title: "Today",
          actor: "owner",
          gate: false,
          automation: "manual",
          task: "",
          run: "",
          failures: [],
          updated: 0,
          source_digest: "",
          recorded_by: "Today",
          when: "success",
          after: [],
          status: "done",
          evidence,
        },
      ],
    };
    const display = (blocked: string) => (
      <Locale.Provider value={language}>
        <Workflow s={snapshot} save={save} record={{ ...record, blocked }} />
      </Locale.Provider>
    );
    const view = render(display(evidence));
    expect(screen.getByRole("alert").textContent).toContain(changed);
    const source = within(screen.getByRole("group", { name: "Today" }));
    expect(source.getByText(evidence)).toBeTruthy();
    expect(source.getByText(/· Today$/, { selector: "small" })).toBeTruthy();
    view.rerender(display("workflow permission denied"));
    expect(screen.getByRole("alert").textContent).toContain(denied);
    view.rerender(display("Today"));
    expect(screen.getByRole("alert").textContent).toContain("Today");
    expect(save).not.toHaveBeenCalled();
  },
);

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
it("hides blocked review actions while retaining evidence and confirmed cancellation", async () => {
  const user = userEvent.setup();
  const save = vi.fn();
  const base: Omit<Flow["steps"][number], "id" | "evidence"> = {
    automation: "manual",
    task: "",
    run: "",
    failures: [],
    updated: 0,
    source_digest: "",
    recorded_by: "",
    actor: "owner",
    title: "Source",
    gate: false,
    when: "success",
    after: [],
    status: "done",
  };
  const steps: Flow["steps"] = [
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
  const flow: Flow = {
    blocked: "",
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
  for (const name of ["Approve", "Reject", "Retry", "Done"])
    expect(screen.queryByRole("button", { name })).toBeNull();
  expect(screen.queryByText("Awaiting local evidence")).toBeNull();
  expect(screen.getByText(/- old \+ new/)).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toContain("edited source");
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(save).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Confirm" }));
  expect(save).toHaveBeenCalledExactlyOnceWith("flow_cancel", {
    id: flow.id,
    revision: String(flow.revision),
  });
});
