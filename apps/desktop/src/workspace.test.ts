import { beforeEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { emptySnapshot, taskFixture, faultFixture } from "./fixtures";
import { readWorkspace, readWindow, readOverview } from "./workspace";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const ipc = vi.mocked(invoke);
beforeEach(() => {
  ipc.mockReset();
});
function part(index: number, version = "13") {
  const s = emptySnapshot();
  s.page = {
    token: "sample." + version,
    unchanged: false,
    index,
    version,
    workspace: "sample",
    size: 100,
    count: 2,
    next: index === 0 ? "continue" : null,
  };
  s.tasks.push(taskFixture(String(index), "Title", "owner"));
  s.note_versions["id" + index] = index;
  return s;
}
it("joins only a complete generation and reuses it on later polls", async () => {
  const signal = new AbortController().signal;
  const last = part(1);
  const poll = part(0);
  poll.page!.unchanged = true;
  poll.tasks = [];
  last.grants = JSON.parse('{"__proto__":"reviewer"}');
  ipc
    .mockResolvedValueOnce(part(0))
    .mockResolvedValueOnce(last)
    .mockResolvedValueOnce(poll);
  const result = await readWorkspace("sample", signal);
  expect(result.tasks.map((t) => t.id)).toEqual(["0", "1"]);
  expect(result.note_versions).toEqual({ id0: 0, id1: 1 });
  expect(Object.hasOwn(result.grants, "__proto__")).toBe(true);
  expect(Object.getPrototypeOf(result.grants)).toBe(Object.prototype);
  expect(ipc).toHaveBeenNthCalledWith(2, "desk", {
    action: "state",
    workspace: "sample",
    args: { page_size: "100", cursor: "continue" },
  });
  const again = await readWorkspace("sample", signal, result);
  expect(again.tasks).toBe(result.tasks);
  expect(ipc).toHaveBeenCalledTimes(3);
});
it("never mixes versions, skips pages or accepts a different workspace", async () => {
  for (const override of [
    { index: 0 },
    { workspace: "foreign" },
    { version: "14" },
    { next: "again" },
    { count: 3 },
  ]) {
    const last = part(1);
    Object.assign(last.page!, override);
    ipc.mockResolvedValueOnce(part(0)).mockResolvedValueOnce(last);
    await expect(
      readWorkspace("sample", new AbortController().signal),
    ).rejects.toThrow("Invalid workspace page");
  }
});
it("stops a cancelled workspace read and propagates stale cursor errors", async () => {
  const controller = new AbortController();
  ipc.mockResolvedValueOnce(part(0));
  const pending = readWorkspace("sample", controller.signal);
  controller.abort();
  await expect(pending).rejects.toThrow();
  expect(ipc).toHaveBeenCalledTimes(1);
  const stale = faultFixture("refresh_required");
  ipc.mockResolvedValueOnce(part(0)).mockRejectedValueOnce(stale);
  await expect(
    readWorkspace("sample", new AbortController().signal),
  ).rejects.toEqual(stale);
});

it("assembles a split overview and retains it across a conditional poll", async () => {
  const header = {
    scope: "dashboard",
    unread: 0,
    token: "sample.1",
    total: 2,
    offset: 0,
    open_tasks: 2,
    unchanged: false,
    blocked: [],
    failures: [],
  };
  const first = {
    ...emptySnapshot(),
    window: { ...header, more: "segment" },
    tasks: [taskFixture("a", "One", "owner")],
  };
  const tail = {
    ...emptySnapshot(),
    window: { ...header, blocked: ["b"], failures: ["f"] },
    tasks: [taskFixture("b", "Two", "owner")],
  };
  ipc
    .mockResolvedValueOnce(first)
    .mockResolvedValueOnce(tail)
    .mockResolvedValueOnce({
      ...emptySnapshot(),
      window: { ...header, unchanged: true },
    });
  const signal = new AbortController().signal;
  const result = await readOverview("sample", signal);
  expect(ipc).toHaveBeenNthCalledWith(2, "desk", {
    action: "state",
    workspace: "sample",
    args: { view: "dashboard", known: header.token, part: "segment" },
  });
  expect(result.tasks.map((t) => t.id)).toEqual(["a", "b"]);
  expect(result.window?.more).toBeUndefined();
  expect(result.window?.blocked).toEqual(["b"]);
  expect(result.window?.failures).toEqual(["f"]);
  expect((await readOverview("sample", signal, result)).tasks).toBe(
    result.tasks,
  );
});
it("keeps all opt-in notification IDs across parts and unchanged polls without reusing a plain dashboard token", async () => {
  const signal = new AbortController().signal;
  const header = {
    scope: "dashboard_alerts",
    token: "sample.4",
    unread: 2,
    total: 1,
    offset: 0,
    open_tasks: 0,
    unchanged: false,
    blocked: [],
    failures: [],
  };
  const message = {
    id: "m1",
    task: "a",
    agent: "b",
    text: "Preview",
    due: "",
    ack: false,
  };
  const previous = {
    ...emptySnapshot(),
    window: { ...header, scope: "dashboard" },
    messages: [message],
  };
  ipc
    .mockResolvedValueOnce({
      ...emptySnapshot(),
      window: { ...header, unread_ids: ["m1", "m2"], more: "segment" },
    })
    .mockResolvedValueOnce({
      ...emptySnapshot(),
      window: { ...header },
      messages: [message],
    })
    .mockResolvedValueOnce({
      ...emptySnapshot(),
      window: { ...header, unchanged: true },
    });
  const result = await readOverview("sample", signal, previous, true);
  expect(ipc).toHaveBeenNthCalledWith(1, "desk", {
    action: "state",
    workspace: "sample",
    args: { view: "dashboard_alerts" },
  });
  expect(result.messages).toEqual([message]);
  const poll = await readOverview("sample", signal, result, true);
  expect(poll.window?.unread_ids).toEqual(["m1", "m2"]);
  expect(poll.messages).toBe(result.messages);
});

it("rebuilds an oversized alert baseline from a fresh split overview and reuses it on the next poll", async () => {
  const signal = new AbortController().signal;
  const header = {
    scope: "overview",
    token: "sample.5",
    total: 4,
    offset: 0,
    open_tasks: 1,
    unchanged: false,
    blocked: [],
    failures: [],
  };
  const message = {
    id: "m1",
    task: "a",
    agent: "b",
    text: "Preview",
    due: "",
    ack: false,
  };
  const compact = { ...header, scope: "dashboard_alerts", total: 2, unread: 3 };
  const previous = {
    ...emptySnapshot(),
    window: { ...compact, token: "sample.4", unread_ids: ["a", "b", "c"] },
  };
  ipc
    .mockRejectedValueOnce(faultFixture("limit_exceeded"))
    .mockResolvedValueOnce({
      ...emptySnapshot(),
      window: { ...header, more: "messages" },
      tasks: [taskFixture("a", "Retained task", "owner")],
    })
    .mockResolvedValueOnce({
      ...emptySnapshot(),
      window: { ...header, more: "tail" },
      messages: [message, { ...message, id: "m2" }],
    })
    .mockResolvedValueOnce({
      ...emptySnapshot(),
      window: { ...header, blocked: ["a"] },
      messages: [{ ...message, id: "m3" }],
    })
    .mockResolvedValueOnce({
      ...emptySnapshot(),
      window: { ...compact, unchanged: true },
    });
  const result = await readOverview("sample", signal, previous, true);
  expect(result.window).toEqual({
    ...compact,
    unread_ids: ["m1", "m2", "m3"],
    blocked: ["a"],
  });
  expect(result.messages).toEqual([message]);
  expect(result.tasks[0].title).toBe("Retained task");
  const next = await readOverview("sample", signal, result, true);
  expect(next.window).toBe(result.window);
  expect(ipc.mock.calls.map(([, request]) => request)).toEqual(
    [
      { view: "dashboard_alerts", known: "sample.4" },
      { view: "overview" },
      { view: "overview", known: "sample.5", part: "messages" },
      { view: "overview", known: "sample.5", part: "tail" },
      { view: "dashboard_alerts", known: "sample.5" },
    ].map((args) => ({ action: "state", workspace: "sample", args })),
  );
});

it("keeps other dashboard faults visible and never combines overflow generations", async () => {
  const signal = new AbortController().signal;
  const limit = faultFixture("limit_exceeded");
  const denied = faultFixture("denied");
  const stale = faultFixture("refresh_required");
  ipc
    .mockRejectedValueOnce(limit)
    .mockRejectedValueOnce(denied)
    .mockRejectedValueOnce(limit)
    .mockResolvedValueOnce({
      ...emptySnapshot(),
      window: {
        scope: "overview",
        token: "sample.5",
        total: 2,
        offset: 0,
        open_tasks: 1,
        unchanged: false,
        blocked: [],
        failures: [],
        more: "tail",
      },
    })
    .mockRejectedValueOnce(stale);
  await expect(readOverview("sample", signal)).rejects.toEqual(limit);
  await expect(readOverview("sample", signal, undefined, true)).rejects.toEqual(
    denied,
  );
  await expect(readOverview("sample", signal, undefined, true)).rejects.toEqual(
    stale,
  );
  expect(ipc).toHaveBeenCalledTimes(5);
});

it("rejects incompatible dashboard counts, previews and alert baselines", async () => {
  const header = {
    scope: "dashboard",
    token: "sample.1",
    total: 1,
    offset: 0,
    open_tasks: 0,
    unchanged: false,
    blocked: [],
    failures: [],
  };
  for (const meta of [
    {},
    { unread: -1 },
    { unread: 2.5 },
    { unread: 0, unread_ids: [] },
    { unread: 2 },
    { unread: 0, scope: "dashboard_alerts" },
  ]) {
    const window = { ...header, ...meta };
    ipc.mockResolvedValueOnce({ ...emptySnapshot(), window });
    await expect(
      readOverview(
        "sample",
        new AbortController().signal,
        undefined,
        window.scope === "dashboard_alerts",
      ),
    ).rejects.toThrow("Invalid workspace page");
  }
});

it("rejects foreign, repeated and inconsistent window continuations", async () => {
  const header = {
    scope: "work",
    token: "sample.1",
    total: 2,
    offset: 0,
    open_tasks: 2,
    unchanged: false,
    blocked: [],
    failures: [],
  };
  for (const changed of [
    { scope: "memory" },
    { more: "segment" },
    { token: "another" },
    { offset: 50 },
    { total: 3 },
    { unread: 4 },
    { unread_ids: ["extra"] },
  ]) {
    ipc
      .mockResolvedValueOnce({
        ...emptySnapshot(),
        window: { ...header, more: "segment" },
      })
      .mockResolvedValueOnce({
        ...emptySnapshot(),
        window: { ...header, ...changed },
      });
    await expect(
      readWindow(
        "sample",
        { view: "work", known: "sample.1" },
        new AbortController().signal,
      ),
    ).rejects.toThrow("Invalid workspace page");
  }
});
