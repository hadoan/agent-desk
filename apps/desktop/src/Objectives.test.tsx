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
  activity: { selection_runs: 0, planning_runs: 0, work_runs: 0, work_tasks: 0, completed_tasks: 0 },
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
    if (request.action === "harness-status") return {
      paused: false, grants: [], executions: [{
        id: "proof", agent: "reader", task: "check", run: "draft",
        capability: "measure", tool: "sample", hypothesis: "Check uptake",
        baseline: "0", expected: "gte 2", observed: "3", metric: "trials",
        evidence: "sha", status: "passed", lesson: "Measured three trials", at: 1,
      }],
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
it("confirms the exact new total without restarting exhausted agents", async () => {
  const { user, requests } = setup([{ ...goal, used: 100, limit: 100 }]);
  await user.click(await screen.findByText("Increase run limit"));
  const input = screen.getByLabelText("New total run limit");
  await user.type(input, "150");
  await user.click(screen.getByText("Review limit"));
  await user.clear(input);
  await user.type(input, "200");
  await user.click(screen.getByText("Review limit"));
  expect(requests.some((r) => r.action === "objective-update")).toBe(false);
  await user.click(screen.getByText("Confirm · 100 → 200"));
  await waitFor(() =>
    expect(requests).toContainEqual({
      workspace: "one",
      action: "objective-update",
      args: {
        id: goal.id,
        fingerprint: goal.fingerprint,
        operation: "increase-limit",
        limit: "200",
        confirm: "increase-limit",
      },
    }),
  );
  expect(requests.some((r) => r.action.startsWith("autonomy-"))).toBe(false);
});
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

it("keeps selection available past 32 steps when the objective has two runs left", async () => {
  const { user } = setup([
    {
      ...goal,
      used: 35,
      limit: 37,
      eligible: ["reader"],
      steps: Array.from({ length: 35 }, (_, i) => ({
        ...goal.steps[0],
        planning: false,
        task: taskFixture(`past-${i}`, "Evidence", "reader"),
      })),
    },
  ]);
  await user.click(await screen.findByText(/Autonomous task selection/));
  expect(screen.getByText("Enable selection")).toBeTruthy();
});

it("enables task selection only after scope confirmation and stops a pending choice", async () => {
  const { user, requests } = setup([
    {
      ...goal,
      eligible: ["reader", "lead"],
      autonomy: [
        {
          agent: "lead",
          objective: goal.id,
          enabled: true,
          state: "choosing",
          remaining: 1,
          codex_budget: 10,
          until_budget: true,
          reason: "",
          task: "",
          selection: "pick1",
          run: "",
        },
      ],
    },
  ]);
  await user.click(await screen.findByText(/Autonomous task selection/));
  expect(screen.getByText("Codex run ceiling · 10")).toBeTruthy();
  expect(screen.getByText("Shared runs left · 1")).toBeTruthy();
  expect(screen.queryByText(/Automatic Codex until/)).toBeNull();
  expect(
    (screen.getByLabelText("Selecting agent") as HTMLSelectElement).value,
  ).toBe("reader");
  await user.click(screen.getByText("Enable selection"));
  expect(requests.some((r) => r.action === "autonomy-enable")).toBe(false);
  await user.click(screen.getByText("Confirm automatic claims"));
  await waitFor(() =>
    expect(requests).toContainEqual({
      workspace: "one",
      action: "autonomy-enable",
      args: {
        objective: goal.id,
        agent: "reader",
        limit: "1",
        confirm: "select",
      },
    }),
  );
  await user.click(screen.getByText("Stop selection"));
  await waitFor(() =>
    expect(requests).toContainEqual({
      workspace: "one",
      action: "autonomy-disable",
      args: { objective: goal.id, agent: "lead" },
    }),
  );
});
it("replies to the original agent in the same objective without a handoff", async () => {
  const { user, requests } = setup([
    {
      ...goal,
      eligible: ["worker", "lead"],
      messages: [
        {
          id: "msg1",
          run: "run1",
          from: "worker",
          to: "lead",
          text: "Which dates?",
          at: 1770000000,
          reply: "",
        },
      ],
    },
  ]);
  await user.click(await screen.findByText(/Agent conversation/));
  await user.click(screen.getByRole("button", { name: "Reply" }));
  await user.type(
    screen.getByLabelText("Manual message"),
    "The last full day.",
  );
  await user.click(screen.getByText("Send internally"));
  await waitFor(() =>
    expect(requests).toContainEqual({
      workspace: "one",
      action: "message-send",
      args: {
        objective: goal.id,
        reply: "msg1",
        from: "lead",
        to: "worker",
        text: "The last full day.",
      },
    }),
  );
  expect(requests.some((r) => r.action === "handoff")).toBe(false);
});

it("posts to the group chat as the owner and lets only the lead close with a final plan", async () => {
  const message = {
    id: "g1",
    run: "",
    from: "owner",
    to: "team",
    text: "What should we test first?",
    at: 1770000000,
    reply: "",
  };
  const plan = {
    ...message,
    id: "g2",
    from: "co-ceo",
    text: "Reader checks coverage first.",
    plan: true,
  };
  const { user, requests } = setup([
    { ...goal, eligible: ["co-ceo", "reader"], messages: [message, plan], plan },
  ]);
  await user.click(await screen.findByText(/Agent conversation/));
  expect(screen.getAllByText("Final plan")).toHaveLength(2);
  expect(screen.getAllByText("Reader checks coverage first.")).toHaveLength(2);
  expect(screen.queryByLabelText("Post as the final plan")).toBeNull();
  const body = screen.getByLabelText("Manual message");
  await user.type(body, "Any objections?");
  await user.click(screen.getByText("Send internally"));
  await waitFor(() =>
    expect(requests).toContainEqual({
      workspace: "one",
      action: "message-send",
      args: {
        objective: goal.id,
        from: "owner",
        to: "team",
        text: "Any objections?",
      },
    }),
  );
  await user.selectOptions(screen.getByLabelText("From agent"), "reader");
  expect(screen.queryByLabelText("Post as the final plan")).toBeNull();
  await user.selectOptions(screen.getByLabelText("From agent"), "co-ceo");
  await user.click(screen.getByLabelText("Post as the final plan"));
  await user.type(screen.getByLabelText("Manual message"), "Revised plan.");
  await user.click(screen.getByText("Send internally"));
  await waitFor(() =>
    expect(requests).toContainEqual({
      workspace: "one",
      action: "message-send",
      args: {
        objective: goal.id,
        from: "co-ceo",
        to: "team",
        text: "Revised plan.",
        plan: "true",
      },
    }),
  );
  // The newest message comes first, below the message box.
  const rows = screen.getAllByRole("article");
  expect(rows[1].textContent).toContain("Reader checks coverage first.");
  expect(rows[2].textContent).toContain("What should we test first?");
  expect(
    screen.getByText("Send internally").compareDocumentPosition(rows[0]) &
      Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  // A group reply stays in the group and cannot come from its author.
  await user.click(screen.getAllByRole("button", { name: "Reply" })[0]);
  await user.type(screen.getByLabelText("Manual message"), "Agreed.");
  await user.click(screen.getByText("Send internally"));
  await waitFor(() =>
    expect(requests).toContainEqual({
      workspace: "one",
      action: "message-send",
      args: {
        objective: goal.id,
        reply: "g2",
        from: "owner",
        to: "team",
        text: "Agreed.",
      },
    }),
  );
});

it("keeps decision history separate from completed work", async () => {
  const { user } = setup([{
    ...goal,
    activity: { selection_runs: 9, planning_runs: 1, work_runs: 3, work_tasks: 3, completed_tasks: 1 },
    steps: [...goal.steps, {
      ...goal.steps[0], planning: false, selection: true,
      task: taskFixture("pick", "Choose next work", "reader"),
    }],
  }]);
  expect(await screen.findByText("1 / 3")).toBeTruthy();
  expect(screen.getByText("Task selections · 9")).toBeTruthy();
  expect(screen.queryByText("Choose next work")).toBeNull();
  await user.click(screen.getByText("Show selection history"));
  expect(screen.getByText("Choose next work")).toBeTruthy();
});

it("shows which agent decides and who only receives assignments", async () => {
  const { user } = setup([
    {
      ...goal,
      autonomy: ["co-ceo", "reader"].map((agent) => ({
        agent, objective: goal.id, enabled: true, decision_lead: "co-ceo",
        state: agent === "reader" ? "standby" : "idle",
        remaining: 8, codex_budget: 10, until_budget: true, reason: "",
        task: "", selection: "", run: "",
      })),
    },
  ]);
  await user.click(await screen.findByText(/Autonomous task selection/));
  expect(screen.getAllByText("Decision lead · co-ceo")).toHaveLength(2);
  expect(screen.getByText("Delegated work only")).toBeTruthy();
  expect(screen.getAllByText("Shared runs left · 8")).toHaveLength(1);
});

it("reviews a scoped tool before saving and surfaces measured evidence", async () => {
  const { user, requests } = setup([{ ...goal, eligible: ["reader"] }]);
  await user.click(await screen.findByText("Execution harness"));
  expect(await screen.findByText("Measured three trials")).toBeTruthy();
  await user.click(screen.getByText("Remember this result"));
  await user.click(screen.getByText("Save for this agent"));
  await waitFor(() => expect(requests.some(r => r.action === "harness-learn" && r.args.scope === "reader")).toBe(true));
  await user.click(screen.getByText("Authorize a tool"));
  await user.type(screen.getByLabelText("Tool ID"), "uptake");
  await user.type(screen.getByLabelText("Purpose"), "Measure interest");
  await user.click(screen.getByLabelText("Tool recipe (JSON)"));
  await user.paste(JSON.stringify({ metric: "trials" }));
  await user.click(screen.getByText("Review tool permission"));
  expect(requests.some(r => r.action === "harness-grant")).toBe(false);
  await user.click(screen.getByText("Confirm tool permission"));
  await waitFor(() => expect(requests.some(r => r.action === "harness-grant" && r.args.agent === "reader" && r.args.objective === goal.id)).toBe(true));
});
