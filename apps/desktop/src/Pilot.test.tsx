import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DeliveryMetrics, PilotComparison, type Comparison } from "./Pilot";
import { Publication } from "./Planning";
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
it("pages revisions newest first and decisions oldest first without changing the source", async () => {
  document.documentElement.lang = "en";
  const user = userEvent.setup();
  const save = vi.fn();
  const revisions = Array.from({ length: 51 }, (_, i) => ({
    revision: i + 1,
    copy: "Revision " + (i + 1),
    destination: "Offline",
    live: "Confirmed",
    expires: 100,
    fingerprint: "v" + (i + 1),
    team: null,
  }));
  const history = revisions.map((v) => ({
    actor: "reviewer",
    status: "changes" as const,
    at: 1,
    revision: v.revision,
    fingerprint: "review-" + v.revision,
  }));
  render(
    <Publication
      record={{ ...record, revision: 52, revisions, history }}
      save={save}
    />,
  );
  await user.click(screen.getByText("Compare revisions"));
  await user.click(screen.getByText("History"));
  expect(screen.getByText("v51 → v52")).toBeTruthy();
  expect(screen.queryByText("v1 → v52")).toBeNull();
  expect(screen.queryByText(/- Revision 51/)).toBeNull();
  expect(screen.getByText("review-1")).toBeTruthy();
  expect(screen.queryByText("review-51")).toBeNull();
  const revisionNav = screen.getByRole("navigation", {
    name: /Compare revisions/,
  });
  await user.click(
    within(revisionNav).getByRole("button", { name: "Next page" }),
  );
  await user.click(screen.getByText("v1 → v52"));
  expect(await screen.findByText(/- Revision 1 \+ Reviewed text/)).toBeTruthy();
  const historyNav = screen.getByRole("navigation", { name: /History/ });
  await user.click(
    within(historyNav).getByRole("button", { name: "Next page" }),
  );
  expect(screen.getByText("review-51")).toBeTruthy();
  expect(screen.queryByText("review-1")).toBeNull();
  expect(revisions[0].revision).toBe(1);
  expect(save).not.toHaveBeenCalled();
});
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

it("pages delivery evidence independently in each window without paging totals", async () => {
  const user = userEvent.setup();
  const open = vi.fn();
  const posts = Array.from({ length: 152 }, (_, index) => ({
    ...record,
    id: "receipt-" + index,
    title: "Evidence " + index,
  }));
  const previousIds = posts.slice(0, 51).map((p) => p.id);
  const currentIds = posts.slice(51).map((p) => p.id);
  const many = {
    ...report,
    previous: { ...before, ids: previousIds, deliveries: 51 },
    current: { ...report.current, ids: currentIds, deliveries: 101 },
  };
  const { rerender } = render(
    <PilotComparison report={many} posts={posts} open={open} />,
  );
  await user.click(screen.getByText("Open delivery records"));
  const previous = within(
    screen.getByRole("group", { name: "Previous 14 days" }),
  );
  const current = within(screen.getByRole("group", { name: "Last 14 days" }));
  expect(current.getAllByRole("button", { name: /^receipt-/ })).toHaveLength(
    50,
  );
  expect(previous.getAllByRole("button", { name: /^receipt-/ })).toHaveLength(
    50,
  );
  expect(screen.queryByText(/Evidence 101$/)).toBeNull();
  await user.click(current.getByRole("button", { name: "Next page" }));
  expect(previous.getByRole("button", { name: /Evidence 0$/ })).toBeTruthy();
  expect(current.getByRole("button", { name: /Evidence 101$/ })).toBeTruthy();
  await user.click(previous.getByRole("button", { name: "Next page" }));
  await user.click(previous.getByRole("button", { name: /Evidence 50$/ }));
  expect(open).toHaveBeenLastCalledWith({ kind: "post", record: posts[50] });
  await user.click(current.getByRole("button", { name: "Next page" }));
  await user.click(current.getByRole("button", { name: /Evidence 151$/ }));
  expect(open).toHaveBeenLastCalledWith({ kind: "post", record: posts[151] });
  const totals = within(screen.getByRole("row", { name: /Deliveries/ }));
  expect(totals.getByText("101")).toBeTruthy();
  expect(totals.getByText("51")).toBeTruthy();
  // A refresh may shrink the report before the matching post list arrives.
  rerender(<PilotComparison report={report} posts={[record]} open={open} />);
  expect(current.getByRole("button", { name: /post-1/ })).toBeTruthy();
  expect(current.getByText("post-2 · Record unavailable")).toBeTruthy();
  expect(screen.queryByText(/Evidence 151$/)).toBeNull();
});

it("keeps measurement versions absolute and preserves unsaved input across pages", async () => {
  const user = userEvent.setup();
  const save = vi.fn();
  const measurements = Array.from({ length: 64 }, (_, i) => ({
    actor: "reviewer-" + i,
    at: 1701209600 + i,
    previous: { ...unknown, qualified: i },
  }));
  render(<DeliveryMetrics record={{ ...record, measurements }} save={save} />);
  await user.type(screen.getByLabelText("Qualified responses"), "12");
  await user.click(screen.getByText(/Measurement history/));
  expect(screen.getByText(/^v0 · reviewer-0 /)).toBeTruthy();
  expect(screen.queryByText(/^v50 ·/)).toBeNull();
  await user.click(screen.getByRole("button", { name: "Next page" }));
  expect(screen.getByText(/^v50 · reviewer-50 /)).toBeTruthy();
  expect(screen.getByText(/^v63 · reviewer-63 /)).toBeTruthy();
  expect(screen.queryByText(/^v0 ·/)).toBeNull();
  expect(save).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Update measurements" }));
  expect(save).toHaveBeenCalledWith(
    "post_metrics",
    expect.objectContaining({
      id: record.id,
      measurement_version: "64",
      qualified: "12",
    }),
  );
});
