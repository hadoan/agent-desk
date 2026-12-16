import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { Editor } from "./Editor";
import { Pages } from "./Pages";
import { agentFixture, emptySnapshot, taskFixture } from "./fixtures";
import type { Message } from "./generated";
import { Locale } from "./i18n";

afterEach(cleanup);
const task = {
  ...taskFixture("DOC-5", "Write release notes", "writer"),
  criteria: "Show the approved version",
};
const first: Message = {
  id: "m1",
  task: task.id,
  agent: task.owner,
  text: "Draft the notes",
  due: "2027-01-03",
  ack: true,
  sender: "owner",
  correlation: "m1",
  depth: 1,
  evidence: "report #2",
  criteria: task.criteria,
};
const next: Message = {
  ...first,
  id: "m2",
  sender: "writer",
  agent: "reviewer",
  ack: false,
  parent: first.id,
  depth: 2,
  evidence: "https://example.invalid/Today",
  criteria: "Save",
  text: "Today",
};

async function setup(record = task, messages: Message[] = []) {
  const user = userEvent.setup();
  const save = vi.fn();
  const agents = [
    agentFixture("writer"),
    { ...agentFixture("reviewer"), kind: "human" },
    { ...agentFixture("old"), status: "archived" },
  ];
  const display = (row: typeof task, history: Message[]) => (
    <Editor
      panel={{ kind: "work", record: row }}
      s={{ ...emptySnapshot(), agents, messages: history, tasks: [row] }}
      open={vi.fn()}
      save={save}
      workspace="sample"
    />
  );
  const view = render(display(record, messages));
  await user.click(screen.getByText("Hand off"));
  const recipient = await screen.findByLabelText(/^Recipient/);
  const send = screen.getByRole("button", { name: "Hand off" });
  const action = screen.getByLabelText(/^Proposed action/);
  const evidence = screen.getByLabelText(/^Evidence references/);
  const criteria = screen.getByLabelText(/^Override acceptance criteria/);
  return {
    user,
    save,
    send,
    action,
    recipient,
    evidence,
    criteria,
    refresh: (row: typeof task, history = messages) =>
      view.rerender(display(row, history)),
  };
}

it("guards an unassigned task with an empty previous owner and omits blank overrides", async () => {
  const { user, recipient, action, criteria, send, save } = await setup({
    ...task,
    owner: "",
    status: "open",
  });
  expect(screen.getByText("Sender · owner")).toBeTruthy();
  expect(within(recipient).queryByRole("option", { name: "old" })).toBeNull();
  await user.selectOptions(recipient, "writer");
  await user.type(action, "Draft");
  await user.type(criteria, "  ");
  await user.click(send);
  expect(save).toHaveBeenCalledExactlyOnceWith("handoff", {
    task: task.id,
    previous: "",
    agent: "writer",
    due: "",
    text: "Draft",
  });
});

it("explicitly continues the latest acknowledged handoff to a human with independent evidence", async () => {
  const { user, recipient, action, evidence, criteria, send, save } =
    await setup(task, [first, { ...first, task: "unrelated", id: "ignored" }]);
  const chain = screen.getByRole("checkbox", {
    name: "Continue this handoff chain",
  });
  expect((chain as HTMLInputElement).checked).toBe(false);
  await user.click(chain);
  await user.selectOptions(recipient, "reviewer");
  await user.type(action, "Verify");
  await user.type(evidence, "Ref #7");
  await user.type(criteria, "Signed");
  fireEvent.change(screen.getByLabelText("Due"), {
    target: { value: "2027-01-04" },
  });
  await user.click(send);
  expect(save).toHaveBeenCalledExactlyOnceWith("handoff", {
    task: task.id,
    previous: "writer",
    agent: "reviewer",
    due: "2027-01-04",
    text: "Verify",
    parent: first.id,
    evidence: "Ref #7",
    criteria: "Signed",
  });
});

it("preserves drafts through refresh, blocks stale chains and requires explicit sender review", async () => {
  const { user, recipient, action, evidence, criteria, send, save, refresh } =
    await setup(task, [first]);
  await user.click(screen.getByRole("checkbox"));
  await user.selectOptions(recipient, "writer");
  await user.type(action, "Revise");
  await user.type(evidence, "doc");
  await user.type(criteria, "check");
  refresh(task, [first, { ...next, agent: task.owner }]);
  expect(screen.getByRole("alert").textContent).toContain(
    "previous handoff changed",
  );
  await user.click(send);
  const changed = { ...task, owner: "reviewer" };
  refresh(changed, [first, next]);
  expect(screen.getByText("Sender · writer")).toBeTruthy();
  expect(screen.getByText("Owner · reviewer")).toBeTruthy();
  await user.click(send);
  expect(save).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: /Use current task/ }));
  expect(screen.getByText("Sender · reviewer")).toBeTruthy();
  await user.click(send);
  expect(save).toHaveBeenCalledExactlyOnceWith("handoff", {
    task: task.id,
    previous: "reviewer",
    agent: "writer",
    text: "Revise",
    due: "",
    evidence: "doc",
    criteria: "check",
  });
});

it("keeps the original criteria visible and never continues a chain by default", async () => {
  const { user, recipient, action, send, save, refresh } = await setup(task, [
    first,
  ]);
  await user.selectOptions(recipient, "reviewer");
  await user.type(action, "Confirm");
  const summary = screen.getByText("Hand off", { selector: "summary" });
  await user.click(summary);
  refresh({ ...task, criteria: "Updated acceptance criteria" });
  await user.click(summary);
  await user.click(screen.getByText("Task when the draft was started"));
  expect(screen.getByText(task.criteria)).toBeTruthy();
  expect(screen.getByDisplayValue("Confirm")).toBeTruthy();
  await user.click(send);
  expect(save).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: /Use current task/ }));
  await user.click(send);
  expect(save).toHaveBeenCalledExactlyOnceWith("handoff", {
    task: task.id,
    previous: "writer",
    agent: "reviewer",
    text: "Confirm",
    due: "",
  });
});

it("enforces UTF-8 limits and keeps drafts readable after closure, without linking legacy or exhausted chains", async () => {
  const legacy: Message = {
    id: "old",
    agent: "writer",
    task: task.id,
    text: "old note",
    due: "",
    ack: true,
  };
  const { action, evidence, criteria, refresh, send, save } = await setup(
    task,
    [legacy],
  );
  expect(screen.queryByRole("checkbox")).toBeNull();
  const disabled = () => (send as HTMLButtonElement).disabled;
  fireEvent.change(action, { target: { value: "Keep me" } });
  fireEvent.change(evidence, { target: { value: "ä".repeat(1025) } });
  expect(disabled()).toBe(true);
  fireEvent.change(evidence, { target: { value: "ä".repeat(1024) } });
  expect(disabled()).toBe(false);
  fireEvent.change(criteria, { target: { value: "ữ".repeat(1366) } });
  expect(disabled()).toBe(true);
  fireEvent.change(criteria, { target: { value: "" } });
  refresh(task, [{ ...first, depth: 8 }]);
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(disabled()).toBe(false);
  refresh(
    task,
    Array.from({ length: 12 }, (_, i) => ({ ...first, id: String(i) })),
  );
  expect(disabled()).toBe(true);
  refresh({ ...task, status: "done" });
  expect(disabled()).toBe(true);
  expect(screen.getByDisplayValue("Keep me")).toBeTruthy();
  expect(save).not.toHaveBeenCalled();
});

it.each([
  ["de", "Nachrichtendetails", "Korrelations-ID", "Bestätigen"],
  ["vi", "Chi tiết tin nhắn", "Mã liên kết", "Xác nhận"],
] as const)(
  "shows traceable Inbox evidence in %s without guessing legacy metadata",
  async (language, details, correlation, acknowledge) => {
    const user = userEvent.setup();
    const save = vi.fn();
    const legacy: Message = {
      id: "old",
      task: "older",
      agent: "worker",
      text: "Old message",
      due: "",
      ack: true,
    };
    render(
      <QueryClientProvider client={new QueryClient()}>
        <Locale.Provider value={language}>
          <Pages
            page="Inbox"
            s={{ ...emptySnapshot(), messages: [legacy, next] }}
            query=""
            workspace="sample"
            open={vi.fn()}
            go={vi.fn()}
            save={save}
          />
        </Locale.Provider>
      </QueryClientProvider>,
    );
    for (const summary of screen.getAllByText(details))
      await user.click(summary);
    expect(await screen.findByText(correlation)).toBeTruthy();
    expect(screen.getByText("Today")).toBeTruthy();
    expect(screen.getByText("Save")).toBeTruthy();
    expect(screen.getByText("https://example.invalid/Today")).toBeTruthy();
    expect(screen.getByText("older → worker")).toBeTruthy();
    expect(screen.queryByText(/owner/)).toBeNull();
    await user.click(screen.getByRole("button", { name: acknowledge }));
    expect(save).toHaveBeenCalledExactlyOnceWith("ack", { id: next.id });
  },
);
