import { beforeEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { emptySnapshot, taskFixture, faultFixture } from "./fixtures";
import { readWorkspace } from "./workspace";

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
