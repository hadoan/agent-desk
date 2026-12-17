import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  cleanup,
  render,
  screen,
  fireEvent,
  within,
  waitFor,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { vi, it, afterEach, expect } from "vitest";
import { App } from "./App";
import { agentFixture, emptySnapshot, faultFixture } from "./fixtures";
import type { Template } from "./generated";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  localStorage.clear();
});
const preview: Template = {
  agents: [agentFixture("seat-1")],
  schedules: [],
  skills: ["decision-brief"],
  restrictions: [
    { scope: "agent", id: "seat-1", capability: "Scheduled runs" },
  ],
  workflows: [
    {
      name: "Review pilot",
      id: "flow-1",
      revision: 1,
      blocked: "",
      status: "draft",
      steps: [
        {
          id: "s1",
          title: "Review the release",
          actor: "owner",
          gate: true,
          after: [],
          when: "success",
          automation: "manual",
          task: "",
          run: "",
          status: "waiting",
          evidence: "",
          failures: [],
          updated: 0,
          source_digest: "",
          recorded_by: "",
        },
      ],
    },
  ],
};
const raw = '{"version":2,"roles":[],"workflows":[],"restrictions":[]}';
function setup() {
  const init = vi.fn();
  const review = vi.fn().mockResolvedValue(preview);
  vi.mocked(invoke).mockImplementation(async (_, payload) => {
    if (!payload || !("action" in payload)) throw Error("unexpected request");
    switch (payload.action) {
      case "workspaces":
        return [];
      case "template-preview":
        return review(payload);
      case "init":
        init(payload);
        return { ok: true };
      case "state":
        return emptySnapshot();
      default:
        throw Error("unexpected command");
    }
  });
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
  return { review, init, client };
}
it("binds the import preview to the exact definition and shows denials and inactive workflows", async () => {
  const { review, init, client } = setup();
  fireEvent.click(await screen.findByText("Import template"));
  const text = screen.getByLabelText("JSON");
  const create = screen.getByRole("button", { name: /Create workspace/ });
  fireEvent.change(text, { target: { value: raw } });
  expect(create.hasAttribute("disabled")).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Review template" }));
  const region = within(
    await screen.findByRole("region", { name: "Template review" }),
  );
  expect(region.getByText("Scheduled runs", { exact: false })).toBeTruthy();
  expect(region.getByText("Review pilot")).toBeTruthy();
  expect(region.getByText("Review the release")).toBeTruthy();
  expect(region.getByText(/No access is granted/)).toBeTruthy();
  expect(review).toHaveBeenCalledWith({
    workspace: "",
    action: "template-preview",
    args: { definition: raw, template: "personal" },
  });
  expect(init).not.toHaveBeenCalled();
  expect(
    JSON.stringify(
      client
        .getQueryCache()
        .getAll()
        .map((q) => q.queryKey),
    ),
  ).not.toContain("restrictions");
  fireEvent.change(text, { target: { value: raw + " " } });
  expect(screen.queryByText("Review pilot")).toBeNull();
  expect(create.hasAttribute("disabled")).toBe(true);
  fireEvent.submit(create.closest("form")!);
  expect(init).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Review template" }));
  await screen.findByText("Review pilot");
  fireEvent.click(create);
  await waitFor(() =>
    expect(init).toHaveBeenCalledWith({
      workspace: "imported",
      action: "init",
      args: { template: "personal", definition: raw + " " },
    }),
  );
});
it("denies an invalid preview and discards imported text when returning to presets", async () => {
  const { review, init } = setup();
  review.mockRejectedValueOnce(faultFixture("invalid_fields"));
  fireEvent.click(await screen.findByText("Import template"));
  const text = screen.getByLabelText("JSON");
  fireEvent.change(text, { target: { value: "malformed" } });
  fireEvent.click(screen.getByRole("button", { name: "Review template" }));
  await screen.findByRole("alert");
  expect(
    screen
      .getByRole("button", { name: /Create workspace/ })
      .hasAttribute("disabled"),
  ).toBe(true);
  fireEvent.click(screen.getByText("Blank"));
  expect((text as HTMLTextAreaElement).value).toBe("");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(init).not.toHaveBeenCalled();
});
