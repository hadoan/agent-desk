import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { Billing } from "./Billing";
import { Locale } from "./i18n";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});
const row = {
  reference: "ref-1",
  agent: "role",
  month: "2026-03",
  run: "test",
  bound: "20",
  actual: "30",
  exceeded_bound: true,
  already_matched: false,
};
const review = {
  workspace: "lab",
  currency: "EUR",
  fingerprint: "a".repeat(64),
  total: "30",
  rows: [row],
};
it("submits only an unchanged statement for the reviewed workspace and warns about overages", async () => {
  const save = vi.fn();
  vi.mocked(invoke).mockResolvedValue(review);
  render(<Billing workspace="lab" currency="EUR" save={save} />);
  const editor = screen.getByLabelText("Statement JSON");
  fireEvent.change(editor, { target: { value: "sample" } });
  fireEvent.click(screen.getByText("Match charges"));
  expect(
    (await screen.findByRole("alert", { hidden: true })).textContent,
  ).toContain("exceeds");
  const confirm = screen.getByLabelText(/Confirm workspace ID/);
  const commit = screen.getByText("Record matched charges");
  fireEvent.change(confirm, { target: { value: "other" } });
  fireEvent.click(commit);
  expect(save).not.toHaveBeenCalled();
  fireEvent.change(confirm, { target: { value: "lab" } });
  fireEvent.click(commit);
  expect(save).toHaveBeenCalledWith("spend-reconcile", {
    statement: "sample",
    confirm: "lab",
    fingerprint: review.fingerprint,
  });
  expect(screen.queryByText("Record matched charges")).toBeNull();
});
it("invalidates old previews after editing and shows matched receipts without another write", async () => {
  const save = vi.fn();
  vi.mocked(invoke)
    .mockResolvedValueOnce(review)
    .mockResolvedValueOnce({
      ...review,
      rows: [{ ...row, already_matched: true }],
    });
  render(
    <Locale.Provider value="de">
      <Billing workspace="lab" currency="EUR" save={save} />
    </Locale.Provider>,
  );
  const editor = screen.getByLabelText("Abrechnung als JSON");
  fireEvent.change(editor, { target: { value: "A" } });
  fireEvent.click(screen.getByText("Beträge zuordnen"));
  fireEvent.change(editor, { target: { value: "B" } });
  fireEvent.click(screen.getByText("Beträge zuordnen"));
  await screen.findByText("Bereits verbucht");
  expect(screen.queryByText("Zugeordnete Beträge verbuchen")).toBeNull();
  expect(save).not.toHaveBeenCalled();
});
