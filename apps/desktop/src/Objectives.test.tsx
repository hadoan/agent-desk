import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, it, expect, vi } from "vitest";
import Objectives from "./Objectives";
import { taskFixture } from "./fixtures";
import type { ObjectiveView } from "./generated";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});
const goal: ObjectiveView = {
  id: "obj-test",
  lead: "co-ceo",
  title: "Acquire new users",
  target: 5,
  metric: "signups",
  due: "2026-12-20",
  days_left: 4,
  daily_target: 2,
  progress: 0,
  sample: 0,
  used: 0,
  limit: 10,
  supervised: false,
  status: "active",
  base: "Visitors",
  advice: "",
  proposed: [],
  can_delegate: false,
  invalid_plan: false,
  fingerprint: "exact",
  steps: [
    {
      task: taskFixture("obj-test-1", "Research communities", "reddit"),
      assigned: "co-ceo",
      planning: true,
      report: "",
      runtime: "manual",
      stage: "ready",
      run_id: "",
      decision: "",
    },
  ],
  observations: [],
  usage: {
    label: "",
    requests: 0,
    incomplete: 0,
    input: "0",
    output: "0",
    cache_write: "0",
    cache_read: "0",
    tokens: "0",
    priced: 0,
    estimated_usd: null,
  },
};
function setup(objectives: ObjectiveView[]) {
  const client = new QueryClient();
  const open = vi.fn();
  const user = userEvent.setup();
  const requests: { action: string; args: Record<string, string> }[] = [];
  vi.mocked(invoke).mockImplementation(async (_cmd, body) => {
    const request = body as (typeof requests)[number];
    requests.push(request);
    if (request.action === "objectives")
      return {
        objectives,
        leads: ["co-ceo"],
        today: "2026-12-17",
        sunday: goal.due,
      };
    if (request.action === "objective-preview") return goal;
    if (request.action === "objective-launch") objectives = [goal];
    return { ok: true };
  });
  render(
    <QueryClientProvider client={client}>
      <Objectives workspace="one" open={open} paused={false} />
    </QueryClientProvider>,
  );
  return { user, open, requests };
}
it("keeps missing observations distinct from a measured zero", async () => {
  setup([{ ...goal, daily_target: null, progress: null }]);
  expect(await screen.findByText("Unknown / 5 signups")).toBeTruthy();
  expect(screen.queryByText("0%")).toBeNull();
  expect(screen.queryByRole("progressbar")).toBeNull();
});
it("requires a fresh plan after edits and launches only the reviewed assignment", async () => {
  const { user, open, requests } = setup([]);
  await user.type(await screen.findByLabelText("Title"), goal.title);
  await user.type(screen.getByLabelText("Metric"), goal.metric);
  await user.type(
    screen.getByLabelText("Comparison metric (optional)"),
    goal.base,
  );
  await user.type(screen.getByLabelText("Target count"), "5");
  await user.type(screen.getByLabelText("Run limit"), "10");
  await user.click(screen.getByText("Preview brief"));
  expect(await screen.findByText("Research communities")).toBeTruthy();
  expect(requests.map((r) => r.action)).toEqual([
    "objectives",
    "objective-preview",
  ]);
  await user.clear(screen.getByLabelText("Target count"));
  expect(screen.queryByText("Prepare lead assessment")).toBeNull();
  await user.type(screen.getByLabelText("Target count"), "5");
  await user.click(screen.getByText("Preview brief"));
  await user.click(await screen.findByText("Prepare lead assessment"));
  await user.click(
    await screen.findByLabelText("Open task · Research communities"),
  );
  expect(open).toHaveBeenCalledWith({
    kind: "work",
    record: goal.steps[0].task,
  });
  expect(requests.find((r) => r.action === "objective-launch")?.args).toEqual({
    title: goal.title,
    base: goal.base,
    context: "",
    metric: "signups",
    lead: "co-ceo",
    target: "5",
    due: goal.due,
    limit: "10",
    supervised: "false",
    fingerprint: "exact",
    confirm: "delegate",
  });
});
it("records cumulative evidence and requires a separate follow-up confirmation", async () => {
  const { user, requests } = setup([
    {
      ...goal,
      advice: "Investigate before publishing",
      proposed: [taskFixture("a", "Study audience", "reddit")],
      can_delegate: true,
      progress: 3,
      observations: [
        {
          channel: "reddit",
          sample: 40,
          count: 3,
          at: 1770000000,
          evidence: "Group A",
        },
      ],
    },
  ]);
  expect(await screen.findByText("60%")).toBeTruthy();
  await user.click(screen.getByText("Record progress"));
  await user.type(screen.getByLabelText("Channel"), "reddit");
  const input = screen.getByLabelText("Verified total");
  await user.clear(input);
  await user.type(input, "4");
  await user.type(screen.getByLabelText("Evidence reference"), "Review B");
  await user.click(screen.getByText("Save progress"));
  await waitFor(() =>
    expect(requests[1].args).toEqual({
      id: "obj-test",
      operation: "record",
      channel: "reddit",
      count: "4",
      sample: "40",
      evidence: "Review B",
      fingerprint: "exact",
    }),
  );
  await user.click(screen.getByText(/Delegate reviewed work/));
  expect(requests.some((r) => r.args.operation === "delegate")).toBe(false);
  await user.click(screen.getByText(/Confirm · Delegate reviewed work/));
  await waitFor(() =>
    expect(
      requests.some(
        (r) => r.args.operation === "delegate" && r.args.confirm === "delegate",
      ),
    ).toBe(true),
  );
});
