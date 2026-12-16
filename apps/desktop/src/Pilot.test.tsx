import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DeliveryMetrics, PilotComparison, type Comparison } from "./Pilot";
import type { Post } from "./api";

afterEach(cleanup);
const record: Post = {
  team: null,
  revisions: [],
  measurements: [],
  prepared_minutes: null,
  review_minutes: null,
  corrections: null,
  submitted: null,
  decided: null,
  delivered: null,
  id: "post-1",
  title: "Example",
  copy: "Reviewed text",
  destination: "Offline",
  evidence: "Fixture",
  fingerprint: "approved-digest",
  qualified: null,
  status: "delivered",
  history: [],
  live: "Confirmed",
  receipt: "Example receipt",
  revision: 2,
  expires: 100,
};
const unknown = {
  prepared_minutes: null,
  review_minutes: null,
  corrections: null,
  approval_seconds: null,
  qualified: null,
};
const empty = {
  prepared_minutes: 0,
  review_minutes: 0,
  corrections: 0,
  approval_seconds: 0,
  qualified: 0,
};
const before = {
  ...unknown,
  from_exclusive: 1700000000,
  through: 1701209600,
  deliveries: 0,
  mean: unknown,
  ids: [],
  coverage: empty,
};
const report: Comparison = {
  previous: before,
  current: {
    ...before,
    from_exclusive: 1701209600,
    through: 1702419200,
    deliveries: 2,
    ids: [record.id, "post-2"],
    prepared_minutes: 18,
    qualified: 0,
    coverage: {
      ...empty,
      prepared_minutes: 2,
      qualified: 2,
      review_minutes: 1,
    },
    mean: { ...unknown, prepared_minutes: 9, qualified: 0 },
  },
  delta: unknown,
  mean_delta: unknown,
};
it("keeps measured zero distinct from missing data and opens supporting records", async () => {
  const user = userEvent.setup();
  const open = vi.fn();
  render(<PilotComparison report={report} posts={[record]} open={open} />);
  expect(screen.getByText("No baseline yet. Change is unknown.")).toBeTruthy();
  const row = (name: RegExp) => within(screen.getByRole("row", { name }));
  expect(row(/Qualified responses/).getAllByText("Unknown")).toHaveLength(2);
  expect(row(/Qualified responses/).getByText("0")).toBeTruthy();
  expect(row(/Review \(min\)/).getByText("1/2")).toBeTruthy();
  expect(row(/Preparation/).getByText("18")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Per delivery" }));
  expect(row(/Preparation/).getByText("9")).toBeTruthy();
  await user.click(screen.getByText("Open delivery records"));
  await user.click(screen.getByRole("button", { name: /post-1/ }));
  expect(open).toHaveBeenCalledWith({ kind: "post", record });
});
it("shows signed changes only for comparable measurements", () => {
  const comparison = {
    ...report,
    previous: { ...report.current, prepared_minutes: 25 },
    delta: { ...unknown, prepared_minutes: -7 },
  };
  render(<PilotComparison report={comparison} posts={[]} open={vi.fn()} />);
  expect(screen.queryByText("No baseline yet. Change is unknown.")).toBeNull();
  expect(screen.getByText("-7")).toBeTruthy();
});
it("submits a separate scoped observation without modifying the delivered copy", async () => {
  const save = vi.fn();
  const user = userEvent.setup();
  render(<DeliveryMetrics record={record} save={save} />);
  await user.type(screen.getByLabelText("Qualified responses"), "0");
  await user.click(screen.getByRole("button", { name: "Update measurements" }));
  expect(save).toHaveBeenCalledWith("post_metrics", {
    measurement_version: "0",
    fingerprint: record.fingerprint,
    id: record.id,
    qualified: "0",
    prepared_minutes: "",
    review_minutes: "",
    corrections: "",
  });
});
