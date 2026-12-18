import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, fireEvent } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import {
  agentFixture,
  emptySnapshot,
  taskFixture,
  manualRun,
} from "./fixtures";
import { LiveTeam, OwnerQueue } from "./LiveTeam";
import type { Brief } from "./generated";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});
function setup() {
  const client = new QueryClient();
  const s = emptySnapshot();
  s.agents = [agentFixture("alice"), agentFixture("bob")];
  s.tasks = [
    taskFixture("T", "Check signups", "alice"),
    taskFixture("B", "Elsewhere", "bob"),
  ];
  s.runs = [manualRun("alice")];
  s.notes = ["alice", "bob", "private"].map((scope) => ({
    id: scope + "-note",
    text: scope + " info",
    scope,
    source: "",
    confidence: "high",
    status: "active",
    pinned: false,
  }));
  s.schedules = [
    {
      id: "start",
      agent: "alice",
      rule: "daily",
      task: "T",
      enabled: true,
      time: "09:00",
      zone: "UTC",
      revision: 1,
    },
  ];
  const live: Brief = {
    summary: "",
    decision: "",
    risks: [],
    team: [
      {
        agent: "alice",
        state: "blocked",
        task: "T",
        run: "",
        remaining: 1,
        blockers: ["missing"],
      },
    ],
    actions: [
      {
        agent: "alice",
        id: "h",
        kind: "handoff",
        objective: "",
        subject: "Review copy",
      },
      {
        agent: "bob",
        id: "g",
        kind: "delegate",
        objective: "g",
        subject: "Weekly signups",
      },
    ],
  };
  return {
    client,
    props: { workspace: "sample", s, live, open: vi.fn(), go: vi.fn() },
  };
}
it("routes ready handoffs and proposals without making decisions", () => {
  const { client, props } = setup();
  render(
    <QueryClientProvider client={client}>
      <OwnerQueue {...props} />
    </QueryClientProvider>,
  );
  fireEvent.click(screen.getByText("Review copy"));
  expect(props.go).toHaveBeenCalledWith("Handoffs", "h");
  fireEvent.click(screen.getByText("Weekly signups"));
  expect(props.go).toHaveBeenCalledWith("Objectives", "g");
  expect(invoke).not.toHaveBeenCalled();
});
it("shows blockers and limits home details to the selected member", async () => {
  const { client, props } = setup();
  vi.mocked(invoke).mockResolvedValue({
    objectives: [{
      id: "signup",
      title: "Signup goal",
      lead: "alice",
      eligible: ["alice", "bob"],
      status: "active",
      steps: [],
      used: 2,
      limit: 6,
      metric: "signups",
      progress: 0,
      target: 5,
      messages: [
        { id: "one", from: "owner", to: "team", text: "Group update", at: 1 },
        { id: "two", from: "bob", to: "carol", text: "Unrelated thread", at: 1 },
      ],
    }],
  });
  const view = (focus?: string) => (
    <QueryClientProvider client={client}>
      <LiveTeam {...props} focus={focus} />
    </QueryClientProvider>
  );
  const { rerender } = render(view());
  fireEvent.click(screen.getByText(/missing/));
  expect(props.go).toHaveBeenCalledWith("Live team", "alice");
  rerender(view("alice"));
  expect(await screen.findByText("Group update")).toBeTruthy();
  expect(screen.queryByText("Unrelated thread")).toBeNull();
  fireEvent.click(screen.getByText("Signup goal"));
  expect(props.go).toHaveBeenCalledWith("Objectives", "signup");
  expect(screen.getByText("alice info")).toBeTruthy();
  expect(screen.getByText(/09:00/)).toBeTruthy();
  expect(
    screen.queryByText(/bob info|private info|Elsewhere|Weekly signups/),
  ).toBeNull();
  fireEvent.click(screen.getByText("Check signups"));
  expect(props.open).toHaveBeenCalledWith({
    kind: "work",
    record: props.s.tasks[0],
  });
});
