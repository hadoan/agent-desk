import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { Handbook } from "./Handbook";
import { faultFixture } from "./fixtures";
import type { HandbookView } from "./generated";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

const view = (changes: Partial<HandbookView> = {}): HandbookView => ({
  path: "C:\\data\\workspaces\\sample\\AGENTS.md",
  exists: true,
  text: "",
  digest: "",
  bytes: 0,
  limit: 8192,
  problem: "",
  repository: "",
  guides: [],
  repository_problem: "",
  ...changes,
});
type Payload = { action: string; args: Record<string, string> };
// Serve reads from `file` and let each test decide how a write ends.
function desk(file: HandbookView, write: (args: Payload["args"]) => unknown) {
  vi.mocked(invoke).mockImplementation(async (_, payload) => {
    const { action, args } = payload as Payload;
    return action === "handbook-show" ? file : write(args);
  });
}
function open() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  render(
    <QueryClientProvider client={client}>
      <Handbook workspace="sample" />
    </QueryClientProvider>,
  );
  return userEvent.setup();
}
const box = async () =>
  (await screen.findByLabelText("Handbook text")) as HTMLTextAreaElement;
const button = (name: string) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;

it("saves an edit against the digest it started from", async () => {
  desk(view({ text: "Old", digest: "d1", bytes: 3 }), (args) =>
    view({ text: args.text, digest: "d2", bytes: 3 }),
  );
  const user = open();
  const area = await box();
  expect(area.value).toBe("Old");
  expect(button("Save").disabled).toBe(true);
  expect(screen.queryByRole("button", { name: "Insert outline" })).toBeNull();
  expect(screen.getByText(/AGENTS\.md$/)).toBeTruthy();
  await user.clear(area);
  await user.type(area, "New");
  await user.click(button("Save"));
  expect(invoke).toHaveBeenCalledWith("desk", {
    workspace: "sample",
    action: "handbook-set",
    args: { text: "New", confirm: "sample", digest: "d1" },
  });
  expect(await screen.findByText("Saved")).toBeTruthy();
  expect((await box()).value).toBe("New");
  expect(button("Save").disabled).toBe(true);
});

it("starts an empty handbook from the outline without a digest", async () => {
  desk(view(), (args) => view({ text: args.text, digest: "d1" }));
  const user = open();
  await box();
  await user.click(button("Insert outline"));
  expect((await box()).value).toContain("## Audience");
  await user.click(button("Save"));
  const sent = vi
    .mocked(invoke)
    .mock.calls.map(([, payload]) => payload as Payload)
    .find((payload) => payload.action === "handbook-set");
  expect(sent?.args.confirm).toBe("sample");
  expect(sent?.args.text).toContain("# About this workspace");
  expect("digest" in (sent?.args ?? {})).toBe(false);
});

it("explains an unusable file and keeps the draft when a save is stale", async () => {
  desk(view({ problem: "credential", bytes: 16 }), () => {
    throw faultFixture("refresh_required");
  });
  const user = open();
  const area = await box();
  expect(
    screen.getByText(/AGENTS\.md appears to contain a credential\./),
  ).toBeTruthy();
  await user.type(area, "Replacement");
  await user.click(button("Save"));
  expect(
    await screen.findByText(
      /The record changed\. Refresh and review it again\./,
    ),
  ).toBeTruthy();
  expect((await box()).value).toBe("Replacement");
  await user.click(button("Reload from file"));
  expect((await box()).value).toBe("");
});

it("blocks a save above the byte limit", async () => {
  desk(view({ limit: 4 }), () => view());
  const user = open();
  await user.type(await box(), "héllo");
  expect(screen.getByText(/6 \/ 4/)).toBeTruthy();
  expect(button("Save").disabled).toBe(true);
});

it("links an optional repository without losing an unsaved draft", async () => {
  desk(view({ text: "Old", digest: "d1" }), (args) =>
    view({
      text: "Old",
      digest: "d1",
      repository: args.path ?? "",
      guides: args.path ? ["AGENTS.md", "CLAUDE.md"] : [],
    }),
  );
  const user = open();
  await user.type(await box(), " and new");
  expect(button("Link repository").disabled).toBe(true);
  expect(screen.queryByRole("button", { name: "Remove link" })).toBeNull();
  await user.type(
    screen.getByLabelText("Source repository (optional)"),
    "C:\\code\\product",
  );
  await user.click(button("Link repository"));
  expect(invoke).toHaveBeenLastCalledWith("desk", {
    workspace: "sample",
    action: "handbook-repository",
    args: { path: "C:\\code\\product", confirm: "sample" },
  });
  expect(await screen.findByText("AGENTS.md, CLAUDE.md")).toBeTruthy();
  expect((await box()).value).toBe("Old and new");
  await user.click(button("Remove link"));
  expect(invoke).toHaveBeenLastCalledWith("desk", {
    workspace: "sample",
    action: "handbook-repository",
    args: { confirm: "sample" },
  });
});

it("explains why a linked repository stops runs", async () => {
  desk(
    view({ repository: "C:\\code", repository_problem: "uncommitted" }),
    () => view(),
  );
  open();
  expect(
    await screen.findByText(/uncommitted changes in its agent guides/),
  ).toBeTruthy();
  expect(button("Remove link").disabled).toBe(false);
});
