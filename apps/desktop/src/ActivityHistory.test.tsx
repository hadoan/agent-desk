import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { ActivityHistory } from "./ActivityHistory";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

function open() {
  const user = userEvent.setup();
  const save = vi.fn().mockResolvedValue(undefined);
  vi.mocked(invoke).mockImplementation(async (_cmd, params) => {
    if (!params || !("action" in params) || !("workspace" in params))
      throw Error("missing envelope");
    const r = params;
    expect(r.workspace).toBe("sample");
    if (r.action === "activity-settings")
      return { version: "180", days: 30, entries: 1000, cleared_through: "0" };
    if (
      r.action !== "history" ||
      !("args" in r) ||
      !r.args ||
      typeof r.args !== "object"
    )
      throw Error("unexpected command");
    const before = "before" in r.args && r.args.before;
    return Array.from({ length: 100 }, (_, i) => ({
      id: String(i),
      version: String(180 - i),
      at: 100,
      action: before ? "older event" : "current event",
      actor: "owner",
    }));
  });
  render(
    <QueryClientProvider
      client={
        new QueryClient({ defaultOptions: { queries: { retry: false } } })
      }
    >
      <ActivityHistory
        workspace="sample"
        save={save}
        matches={() => true}
        event={(row) => <p key={row.id}>{row.action}</p>}
      />
    </QueryClientProvider>,
  );
  return { user, save };
}

it("uses the last visible version as the page cursor", async () => {
  const { user } = open();
  await screen.findAllByText("current event");
  await user.click(screen.getByRole("button", { name: "Older" }));
  expect((await screen.findAllByText("older event")).length).toBe(100);
  expect(invoke).toHaveBeenCalledWith("desk", {
    workspace: "sample",
    action: "history",
    args: { before: "81" },
  });
});

it("requires confirmation and the displayed workspace version to clear", async () => {
  const { user, save } = open();
  await user.click(screen.getByText("History settings"));
  const summary = await screen.findByText("Clear visible history", {
    selector: "summary",
  });
  await user.click(summary);
  const controls = within(summary.parentElement!);
  await user.type(controls.getByLabelText(/Workspace ID/), "sample");
  await user.click(
    controls.getByRole("button", { name: "Clear visible history" }),
  );
  expect(save).not.toHaveBeenCalled();
  await user.click(controls.getByRole("button", { name: "Confirm" }));
  expect(save).toHaveBeenCalledWith("activity-clear", {
    version: "180",
    confirm: "sample",
  });
});
