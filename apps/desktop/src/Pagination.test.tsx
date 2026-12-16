import { afterEach, beforeAll, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Pages } from "./Pages";
import { Pagination, combine, pageSize, rows } from "./Pagination";
import {
  agentFixture,
  emptySnapshot,
  manualRun,
  taskFixture,
} from "./fixtures";
import type { Snapshot } from "./api";
import type { Page } from "./navigation";
import { Locale, type Language } from "./i18n";

beforeAll(() => (document.documentElement.lang = "en"));
afterEach(cleanup);
const data = <T,>(count: number, create: (i: number) => T) =>
  Array.from({ length: count }, (_, i) => create(i));
function fixture(page: Page, s: Snapshot, query = "") {
  const client = new QueryClient({
    defaultOptions: { queries: { enabled: false, gcTime: 0 } },
  });
  const open = vi.fn(),
    save = vi.fn(),
    go = vi.fn();
  const setup = (state: Snapshot, query: string, workspace: string) => (
    <QueryClientProvider client={client}>
      <Pages {...{ page, query, open, save, go, workspace }} s={state} />
    </QueryClientProvider>
  );
  const view = render(setup(s, query, "one"));
  return {
    ...view,
    open,
    save,
    go,
    update: (state = s, term = query, workspace = "one") =>
      view.rerender(setup(state, term, workspace)),
  };
}
const next = () => fireEvent.click(screen.getByText("Next page"));
it("does not construct off-page rows even across section boundaries", () => {
  const create = vi.fn((n: number) => <span key={n}>{n}</span>);
  const sections = combine([
    rows(
      data(49, (i) => i),
      create,
    ),
    rows([], create),
    rows(
      data(10000, (i) => i + 49),
      create,
    ),
  ]);
  expect(create).not.toHaveBeenCalled();
  render(
    <Pagination label="Scope" total={sections.total}>
      {sections.render}
    </Pagination>,
  );
  expect(create).toHaveBeenCalledTimes(pageSize);
  expect(screen.getByText("49")).toBeTruthy();
  expect(screen.queryByText("50")).toBeNull();
  create.mockClear();
  next();
  expect(create).toHaveBeenCalledTimes(pageSize);
  expect(screen.getByText("99")).toBeTruthy();
  expect(screen.queryByText("49")).toBeNull();
});
it("supports a keyboard jump, announces ranges and clamps after deletions", async () => {
  const user = userEvent.setup();
  const s = emptySnapshot();
  s.tasks = data(151, (i) => taskFixture(String(i), "Work " + i, "owner"));
  const { update, open } = fixture("Work", s);
  const nav = within(
    screen.getByRole("navigation", { name: "Work · Pagination" }),
  );
  const input = nav.getByRole("spinbutton", { name: "Page number" });
  await user.clear(input);
  await user.type(input, "4{Enter}");
  expect(document.activeElement).toBe(nav.getByRole("status"));
  expect(document.activeElement?.textContent).toContain("151–151 of 151");
  expect(
    nav.getByRole("button", { name: "Next page" }).hasAttribute("disabled"),
  ).toBe(true);
  fireEvent.click(screen.getByText("Work 150"));
  expect(open).toHaveBeenCalledWith({ kind: "work", record: s.tasks[150] });
  update({ ...s, tasks: s.tasks.slice(0, 51) });
  expect(screen.getByText("Work 50")).toBeTruthy();
  update();
  expect(nav.getByRole("status").textContent).toContain("Page 2 of 4");
  fireEvent.click(screen.getByText("Back to page controls"));
  expect(document.activeElement).toBe(nav.getByLabelText("Page number"));
  fireEvent.change(screen.getByLabelText("Filter"), {
    target: { value: "work" },
  });
  expect(screen.getByText("Work 0")).toBeTruthy();
  next();
  fireEvent.click(screen.getByText("Board"));
  expect(screen.getByText("Work 0")).toBeTruthy();
  next();
  expect(screen.getByText("Work 50")).toBeTruthy();
  expect(screen.queryByText("Work 0")).toBeNull();
});
it("uses one global page for workspace search, resets on term or workspace and retains group actions", () => {
  const s = emptySnapshot();
  s.tasks = data(48, (i) => taskFixture("t" + i, "Match " + i, "owner"));
  s.notes = data(66, (i) => ({
    id: "n" + i,
    text: "Match memo " + i,
    scope: "private",
    source: "owner",
    confidence: "high",
    pinned: false,
    status: "active",
  }));
  const { update, container, go } = fixture("Today", s, "match");
  expect(container.querySelectorAll(".row")).toHaveLength(pageSize);
  expect(screen.getByText("Match memo 1")).toBeTruthy();
  expect(screen.queryByText("Match memo 2")).toBeNull();
  next();
  expect(screen.queryByRole("heading", { name: "Work" })).toBeNull();
  expect(screen.getByText("Match memo 2")).toBeTruthy();
  fireEvent.click(screen.getByLabelText("View all · Memory"));
  expect(go).toHaveBeenCalledWith("Memory");
  update(s, "memo");
  expect(screen.getByText("Match memo 0")).toBeTruthy();
  next();
  update(s, "memo", "two");
  expect(screen.getByText("Match memo 0")).toBeTruthy();
  update(s, "no matches");
  expect(screen.getByText("No results")).toBeTruthy();
  expect(screen.queryByRole("navigation")).toBeNull();
});
it("keeps decisions first, pages into unacknowledged messages, and saves the exact message", () => {
  const s = emptySnapshot();
  s.runs = data(49, (i) => ({
    ...manualRun("owner"),
    id: "r" + i,
    task: "review " + i,
  }));
  s.messages = data(3, (i) => ({
    id: "m" + i,
    task: "task",
    agent: "owner",
    text: "Message " + i,
    due: "",
    ack: i === 0,
  }));
  const { save } = fixture("Inbox", s);
  expect(screen.getByText("Message 1")).toBeTruthy();
  expect(screen.queryByText("Message 0")).toBeNull();
  next();
  fireEvent.click(screen.getByText("Acknowledge"));
  expect(save).toHaveBeenCalledExactlyOnceWith("ack", { id: "m2" });
  expect(screen.getByText("Message 0")).toBeTruthy();
});
it("traverses a deep reporting chain without recursively rendering the whole chart", () => {
  const s = emptySnapshot();
  s.agents = data(3000, (i) => ({
    ...agentFixture("role-" + i),
    manager: i ? "role-" + (i - 1) : "",
  }));
  const { container, open } = fixture("Organization", s);
  fireEvent.click(screen.getByText("Chart"));
  expect(container.querySelectorAll(".tree")).toHaveLength(50);
  next();
  expect(container.querySelectorAll(".tree")).toHaveLength(50);
  fireEvent.click(screen.getByText("role-50"));
  expect(open).toHaveBeenCalledWith({
    kind: "agent",
    record: s.agents[50],
    human: false,
  });
});
it.each([
  "Activity",
  "Skills",
  "Memory",
  "Schedules",
  "Workflows",
  "Outbox",
  "Agents",
] as const)("bounds rows in %s and exposes all remaining entries", (page) => {
  const s = emptySnapshot();
  s.agents = data(51, (i) => agentFixture(String(i)));
  s.runs = data(51, (i) => ({ ...manualRun("owner"), id: String(i) }));
  s.skills = data(51, (i) => ({
    id: String(i),
    name: "Skill",
    text: "",
    description: "",
    path: "",
    digest: "one",
    reviewed: false,
  }));
  s.notes = data(51, (i) => ({
    id: String(i),
    text: "Memo",
    scope: "private",
    source: "owner",
    confidence: "high",
    pinned: false,
    status: "active",
  }));
  s.schedules = data(51, (i) => ({
    id: String(i),
    time: "08:00",
    zone: "UTC",
    agent: "owner",
    task: "",
    enabled: false,
    rule: "daily",
    revision: 1,
  }));
  s.board.flows = data(51, (i) => ({
    id: String(i),
    name: "Flow",
    status: "active",
    revision: 1,
    blocked: "",
    steps: [],
  }));
  s.board.posts = data(51, (i) => ({
    id: String(i),
    title: "Draft",
    copy: "",
    status: "draft",
    revision: 1,
    destination: "",
    evidence: "",
    live: "",
    receipt: "",
    fingerprint: "",
    expires: 0,
    measurements: [],
    team: null,
    qualified: null,
    submitted: null,
    decided: null,
    delivered: null,
    prepared_minutes: null,
    review_minutes: null,
    corrections: null,
    history: [],
    revisions: [],
  }));
  const { container } = fixture(page, s);
  expect(container.querySelectorAll(".row")).toHaveLength(50);
  next();
  expect(container.querySelectorAll(".row")).toHaveLength(1);
});
it("localizes control labels and range announcements", () => {
  const setup = (lang: Language) => (
    <Locale.Provider value={lang}>
      <Pagination label="Test" total={72}>
        {() => null}
      </Pagination>
    </Locale.Provider>
  );
  const { rerender } = render(setup("de"));
  fireEvent.click(screen.getByText("Nächste Seite"));
  expect(screen.getByRole("status").textContent).toContain("Seite 2 von 2");
  rerender(setup("vi"));
  fireEvent.click(screen.getByText("Trang trước"));
  expect(screen.getByRole("status").textContent).toContain("Trang 1 trên 2");
});
