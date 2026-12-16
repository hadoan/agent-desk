import { emptySnapshot } from "./fixtures";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import type { Snapshot } from "./api";
import { Engineering } from "./Engineering";
import { GitHandoff, type Handoff } from "./GitHandoff";
import { Locale } from "./i18n";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.setConfig({ testTimeout: 30000 });
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

const task = {
  id: "TEST-1",
  owner: "engineer",
  status: "claimed",
  priority: "high",
  title: "Correct fixture",
  criteria: "Render sample text",
  dependencies: "",
  link: "",
  due: "",
  collaborators: "",
  branch: "",
};
const actor = {
  id: "engineer",
  kind: "agent",
  status: "active",
  goal: "",
  role: "Engineer",
  name: "Engineer",
  department: "",
  skill: "brief",
  manager: "owner",
  runtime: "manual",
};
const base: Snapshot = {
  ...emptySnapshot(),
  agents: [actor],
  tasks: [task, { ...task, id: "UNCLAIMED", status: "open" }],
  skills: [],
  notes: [],
  runs: [],
  messages: [],
  events: [],
  schedules: [],
  used: 0,
  limit: 10,
  paused: false,
};
import type { GitTicket as Ticket } from "./generated";
const ticket: Ticket = {
  target: "",
  scope: "",
  revision: "",
  reviewer: "",
  started: 0,
  task: task.id,
  agent: actor.id,
  path: "X:\\Example\\Code",
  parent: "X:\\Example\\Changes",
  issue: "14",
  base: "base-revision",
  branch: "desk/ticket-14",
  worktree: "X:\\Example\\Changes\\ticket-14",
  tests: "Check rendered text",
  file: "sample.md",
  evidence: "Fixture passed",
  tree: "tree-v1",
  fingerprint: "exact-fingerprint",
  expires: 9999999999,
  status: "staged",
  receipt: "",
};

function fixture(initial?: Ticket) {
  const user = userEvent.setup();
  const save = vi.fn().mockResolvedValue(undefined);
  const setup = (current?: Ticket, state = base) => {
    const snapshot = {
      ...state,
      engineering: { tickets: current ? [current] : [] },
    };
    return <Engineering s={snapshot} save={save} workspace="sample" />;
  };
  const mounted = render(setup(initial));
  return {
    user,
    save,
    update: (current: Ticket, state = base) =>
      mounted.rerender(setup(current, state)),
    select: () => user.selectOptions(screen.getByRole("combobox"), task.id),
  };
}
describe("local engineering approval", () => {
  it("limits the picker to claimed work, requests an explicit plan and requires separate checkout consent", async () => {
    const { user, save, select, update } = fixture();
    expect(screen.queryByText(/UNCLAIMED/)).toBeNull();
    await select();
    expect(invoke).not.toHaveBeenCalled();
    await user.type(screen.getByLabelText(/^Repository folder/), ticket.path);
    await user.type(
      screen.getByLabelText(/^Worktree parent folder/),
      ticket.parent,
    );
    await user.type(screen.getByLabelText("Issue number"), ticket.issue);
    await user.type(screen.getByLabelText(/^Test plan/), ticket.tests);
    await user.click(screen.getByRole("button", { name: "Preview ticket" }));
    expect(save).toHaveBeenCalledWith("git-plan", {
      path: ticket.path,
      parent: ticket.parent,
      task: task.id,
      issue: ticket.issue,
      tests: ticket.tests,
    });
    update({ ...ticket, status: "planned" });
    expect(screen.getByText(ticket.worktree)).toBeTruthy();
    const checkout = screen.getByRole("button", { name: "Create worktree" });
    await user.click(checkout);
    expect(save).toHaveBeenCalledTimes(1);
    await user.click(screen.getByRole("checkbox"));
    await user.click(checkout);
    expect(save).toHaveBeenLastCalledWith("git-checkout", {
      task: task.id,
      fingerprint: ticket.fingerprint,
    });
  });
  it("requires safe relative paths and explicit check attestation before staging", async () => {
    const { user, save, select } = fixture({
      ...ticket,
      status: "ready",
      file: "",
    });
    await select();
    const name = screen.getByLabelText(/^File paths/);
    const stage = screen.getByRole("button", { name: "Stage files" });
    await user.type(name, "../other");
    await user.type(
      screen.getByLabelText(/^Successful check evidence/),
      ticket.evidence,
    );
    await user.click(stage);
    expect(save).not.toHaveBeenCalled();
    await user.click(screen.getByRole("checkbox"));
    await user.click(stage);
    expect(save).not.toHaveBeenCalled();
    await user.clear(name);
    await user.type(name, "src/file.rs{Enter}src/FILE.rs");
    await user.click(screen.getByRole("checkbox"));
    await user.click(stage);
    expect(save).not.toHaveBeenCalled();
    await user.clear(name);
    await user.type(name, ticket.file);
    await user.click(stage);
    expect(save).not.toHaveBeenCalled();
    await user.click(screen.getByRole("checkbox"));
    await user.click(stage);
    expect(save).toHaveBeenCalledWith("git-stage", {
      task: task.id,
      file: ticket.file,
      evidence: ticket.evidence,
    });
  });
  it("lists changes on demand and stages only the selected paths", async () => {
    const { user, save, select } = fixture({
      ...ticket,
      status: "ready",
      file: "",
    });
    await select();
    expect(invoke).not.toHaveBeenCalled();
    vi.mocked(invoke).mockResolvedValueOnce({
      files: [
        { path: "src/main.rs", kind: "modified", staged: false },
        { path: "tests/new case.rs", kind: "added", staged: false },
        { path: "keep.txt", kind: "modified", staged: false },
      ],
      unsupported: 1,
    });
    await user.click(screen.getByRole("button", { name: "List changes" }));
    expect(invoke).toHaveBeenLastCalledWith("desk", {
      action: "git-diff",
      workspace: "sample",
      args: { task: task.id, list: "true" },
    });
    expect(await screen.findByText(/Unsupported entries/)).toBeTruthy();
    await user.click(screen.getByRole("checkbox", { name: /src\/main.rs/ }));
    await user.type(
      screen.getByLabelText(/^Successful check evidence/),
      ticket.evidence,
    );
    const confirm = screen.getByRole("checkbox", { name: /I verified/ });
    await user.click(confirm);
    await user.click(
      screen.getByRole("checkbox", { name: /tests\/new case.rs/ }),
    );
    const submit = screen.getByRole("button", { name: "Stage files" });
    await user.click(submit);
    expect(save).not.toHaveBeenCalled();
    await user.click(confirm);
    await user.click(submit);
    expect(save).toHaveBeenCalledWith("git-stage", {
      task: task.id,
      file: "src/main.rs\ntests/new case.rs",
      evidence: ticket.evidence,
    });
  });
  it("keeps hidden direction changes out of a commit approval", async () => {
    const { user, select, save } = fixture(ticket);
    await select();
    vi.mocked(invoke).mockResolvedValueOnce({
      ticket,
      diff: "+ confusion" + String.fromCodePoint(0x202e),
    });
    await user.click(
      screen.getByRole("button", { name: "Review staged diff" }),
    );
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Commit locally" })).toBeNull();
    expect(save).not.toHaveBeenCalled();
  });
  it("never approves stale content and clears consent when the review fingerprint changes", async () => {
    const { user, save, select, update } = fixture(ticket);
    await select();
    expect(invoke).not.toHaveBeenCalled();
    const read = screen.getByRole("button", { name: "Review staged diff" });
    vi.mocked(invoke).mockResolvedValueOnce({
      ticket: { ...ticket, fingerprint: "stale" },
      diff: "ignored",
    });
    await user.click(read);
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.queryByText("ignored")).toBeNull();
    expect(screen.queryByRole("button", { name: "Commit locally" })).toBeNull();
    vi.mocked(invoke).mockResolvedValueOnce({ ticket, diff: "+ reviewed" });
    await user.click(read);
    expect(await screen.findByText("+ reviewed")).toBeTruthy();
    await user.click(screen.getByRole("checkbox", { name: /I approve/ }));
    const refreshed = {
      ...ticket,
      fingerprint: "replacement",
      tree: "tree-v2",
    };
    update(refreshed);
    expect(screen.queryByRole("button", { name: "Commit locally" })).toBeNull();
    vi.mocked(invoke).mockResolvedValueOnce({
      ticket: refreshed,
      diff: "+ revised",
    });
    await user.click(
      screen.getByRole("button", { name: "Review staged diff" }),
    );
    const commit = await screen.findByRole("button", {
      name: "Commit locally",
    });
    await user.click(commit);
    expect(save).not.toHaveBeenCalled();
    await user.click(screen.getByRole("checkbox", { name: /I approve/ }));
    await user.click(commit);
    await waitFor(() =>
      expect(save).toHaveBeenCalledWith("git-commit", {
        task: task.id,
        fingerprint: refreshed.fingerprint,
      }),
    );
    expect(invoke).toHaveBeenLastCalledWith("desk", {
      workspace: "sample",
      action: "git-diff",
      args: { task: task.id },
    });
  });
  it("only offers reconciliation for an interrupted commit", async () => {
    const { user, save, select, update } = fixture({
      ...ticket,
      status: "committing",
    });
    await select();
    expect(screen.queryByRole("button", { name: "Commit locally" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Reconcile" }));
    expect(save).toHaveBeenCalledWith("git-reconcile", { task: task.id });
    update({ ...ticket, status: "committed", receipt: "local-revision" });
    expect(screen.getByText("local-revision")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });
  it("blocks expired plans and tickets where ownership has changed", async () => {
    const { select, update } = fixture({
      ...ticket,
      status: "planned",
      expires: 1,
    });
    await select();
    expect(screen.getByText(/^Expired/)).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Create worktree" }),
    ).toBeNull();
    update(ticket, { ...base, tasks: [{ ...task, owner: "replacement" }] });
    expect(screen.getByText(/claimant has changed/)).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });
  it("shows a localized empty state without reading any repositories", () => {
    const snapshot = { ...base, tasks: [], engineering: { tickets: [] } };
    render(
      <Locale.Provider value="de">
        <Engineering s={snapshot} workspace="sample" save={vi.fn()} />
      </Locale.Provider>,
    );
    expect(screen.getByText("Lokale Git-Tickets")).toBeTruthy();
    expect(screen.getByText(/Übernehmen Sie zuerst/)).toBeTruthy();
    expect(invoke).not.toHaveBeenCalled();
  });
});

const ambiguous: Handoff = {
  checked_at: 1,
  restored: false,
  version: 4,
  target: {
    account: "fixture",
    repository: "example/product",
    repository_id: "123",
    issue: "14",
    branch: "desk/ticket-14",
    head: "b".repeat(40),
    base: "a".repeat(40),
    base_branch: "main",
    project: null,
  },
  status: "escalate",
  next: null,
  pending: "draft",
  reason: "outcome_unknown",
  pull: "",
  item: "",
  linked: false,
  expires: 0,
  fingerprint: "",
};

it.each([
  ["de", "Das Ergebnis der vorgemerkten Aktion ist unbestätigt."],
  ["vi", "Kết quả của thao tác đã ghi nhận chưa được xác nhận."],
] as const)(
  "explains uncertain handoffs in %s and keeps the code and URL intact",
  async (language, message) => {
    const save = vi.fn();
    const pull = "https://github.com/example/product/pull/42";
    const view = render(
      <Locale.Provider value={language}>
        <GitHandoff
          record={{ ...ambiguous, pull }}
          save={save}
          head={ambiguous.target.head}
          task={task.id}
        />
      </Locale.Provider>,
    );
    await userEvent.setup().click(view.container.querySelector("summary")!);
    const warning = await screen.findByRole("alert");
    expect(warning.textContent).toContain(message);
    expect(warning.textContent).toContain(ambiguous.reason);
    expect(view.container.textContent).toContain(pull);
    expect(save).not.toHaveBeenCalled();
    expect(invoke).not.toHaveBeenCalled();
  },
);

it("never marks an ambiguous handoff for a second attempt", async () => {
  const initial: Ticket = {
    ...ticket,
    status: "committed",
    receipt: "b".repeat(40),
    handoff: ambiguous,
  };
  const { user, save, select } = fixture(initial);
  await select();
  await user.click(screen.getByText("Manual GitHub follow-up"));
  expect(await screen.findByRole("alert")).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: "Reserve manual follow-up" }),
  ).toBeNull();
  await user.click(
    screen.getByRole("button", {
      name: "Outcome uncertain or multiple matches",
    }),
  );
  expect(save).toHaveBeenCalledOnce();
  expect(save).toHaveBeenCalledWith(
    "git-handoff",
    expect.objectContaining({
      task: task.id,
      phase: "observe",
      version: "4",
      head: initial.receipt,
    }),
  );
  expect(JSON.parse(save.mock.calls[0][1].observation).complete).toBe(false);
  expect(invoke).not.toHaveBeenCalled();
});
