import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, it, vi } from "vitest";
import { UsageReport } from "./UsageReport";
import type { UsageRow } from "./generated";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

const row: UsageRow = {
  label: "anthropic",
  requests: 2,
  priced: 1,
  incomplete: 1,
  input: "18446744073709551615",
  output: "10",
  cache_write: "4",
  cache_read: "2",
  tokens: "18446744073709551631",
  estimated_usd: "0.00061830",
};

it("loads on demand, keeps exact counters and clears stale totals when changing periods", async () => {
  const user = userEvent.setup();
  const client = new QueryClient();
  vi.mocked(invoke)
    .mockResolvedValueOnce({ total: row, rows: [row], omitted: 0 })
    .mockResolvedValueOnce({
      total: row,
      rows: [{ ...row, label: "2026-W48" }],
      omitted: 0,
    })
    .mockResolvedValueOnce({
      total: { ...row, requests: 0 },
      rows: [],
      omitted: 0,
    });
  render(
    <QueryClientProvider client={client}>
      <UsageReport workspace="one" />
    </QueryClientProvider>,
  );
  expect(invoke).not.toHaveBeenCalled();
  await user.click(screen.getByText("Show report"));
  expect(await screen.findByText("1 / 2")).toBeTruthy();
  expect(screen.getAllByText("$0.0006183")).toHaveLength(3);
  expect(screen.getAllByText(/18.446.744.073.709.551.631/)).toHaveLength(3);
  expect(screen.getByText(/Requests with missing counts/)).toBeTruthy();
  await user.selectOptions(screen.getByLabelText("Group by"), "week");
  expect(await screen.findByText("2026-W48")).toBeTruthy();
  await user.selectOptions(screen.getByLabelText("Period (UTC)"), "7");
  expect(
    await screen.findByText("No provider requests in this period."),
  ).toBeTruthy();
  expect(screen.queryByText("2026-W48")).toBeNull();
  expect(invoke).toHaveBeenLastCalledWith("desk", {
    workspace: "one",
    action: "usage-report",
    args: { group: "week", days: "7" },
  });
  client.clear();
});
