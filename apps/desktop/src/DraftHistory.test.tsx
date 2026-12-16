import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { Run } from "./generated";
import { Locale } from "./i18n";
import { DraftHistory } from "./DraftHistory";

const read = vi.hoisted(() => vi.fn());
vi.mock("./api", () => ({ useRead: read }));
afterEach(() => {
  cleanup();
  read.mockReset();
});
const run: Run = {
  id: "one",
  agent: "editor",
  task: "draft",
  runtime: "demo",
  status: "succeeded",
  decision: "pending",
  fingerprint: "new",
  text: "📚 17 cases",
  destination: "Desk B",
  input: "",
  receipt: "",
  created: 1,
  expires: 1000,
  attempt: 1,
};
const prior = {
  editor: "owner",
  edited_at: 3,
  text: "📚 12 cases",
  destination: "Desk A",
  fingerprint: "old",
  decision: "approved",
  review: { actor: "reviewer", decision: "approved", at: 2 },
};

it("reads only the expanded draft and compares text and recipient with the chosen revision", async () => {
  read.mockReturnValue({
    data: {
      id: "one",
      fingerprint: "new",
      revisions: [
        { ...prior, fingerprint: "first", text: "Initial report" },
        prior,
      ],
    },
  });
  const { container } = render(<DraftHistory workspace="desk" run={run} />);
  expect(read).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Draft history"));
  const select = await screen.findByRole("combobox");
  expect(read).toHaveBeenCalledWith("desk", [
    "draft-history",
    { id: "one", fingerprint: "new" },
  ]);
  expect(screen.getByText("reviewer")).toBeTruthy();
  const values = (tag: string) =>
    Array.from(container.querySelectorAll(tag), (node) => node.textContent);
  expect(values("del")).toEqual(["A", "2"]);
  expect(values("ins")).toEqual(["B", "7"]);
  expect(values("pre")).toEqual([
    "Desk A",
    "Desk B",
    "📚 12 cases",
    "📚 17 cases",
  ]);
  fireEvent.change(select, { target: { value: "1" } });
  expect(values("pre")[2]).toBe("Initial report");
});
it("never displays evidence for another fingerprint", async () => {
  read.mockReturnValue({
    data: { id: "one", fingerprint: "stale", revisions: [prior] },
  });
  render(
    <Locale.Provider value="de">
      <DraftHistory workspace="desk" run={run} />
    </Locale.Provider>,
  );
  fireEvent.click(screen.getByText("Entwurfsverlauf"));
  expect(await screen.findByRole("alert")).toBeTruthy();
  expect(screen.queryByText("reviewer")).toBeNull();
});
