import { emptySnapshot } from "./fixtures";
import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { MemoryEditor } from "./Memory";
import type { Snapshot } from "./api";
import type { Note } from "./generated";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});
function open() {
  const record: Note = {
    id: "planning",
    scope: "private",
    text: "Retained text",
    source: "Check",
    confidence: "high",
    status: "active",
    pinned: false,
  };
  const s: Snapshot = { ...emptySnapshot(), note_versions: { planning: 3 } };
  const save = vi.fn().mockResolvedValue(undefined);
  render(<MemoryEditor record={record} workspace="sample" s={s} save={save} />);
  return { save, user: userEvent.setup() };
}

it("previews only the selected scope and saves an explicit proposal", async () => {
  const { user, save } = open();
  vi.mocked(invoke).mockResolvedValue({
    digest: "digest",
    scope: "private",
    text: "First lines",
    source: "Extracts",
  });
  await user.click(screen.getByText(/Summary proposal/));
  await user.click(screen.getByRole("button", { name: "Preview summary" }));
  expect(invoke).toHaveBeenCalledWith("desk", {
    workspace: "sample",
    action: "note-summary",
    args: { scope: "private" },
  });
  expect(await screen.findByText("First lines")).toBeTruthy();
  expect(save).not.toHaveBeenCalled();
  await user.type(screen.getByLabelText(/New note ID/), "overview");
  await user.click(screen.getByRole("button", { name: "Save proposal" }));
  expect(save).toHaveBeenCalledWith("note-propose", {
    id: "overview",
    scope: "private",
    digest: "digest",
  });
});

it("requires a second click and the note ID before removal", async () => {
  const { user, save } = open();
  await user.click(screen.getByText("Remove note", { selector: "summary" }));
  await user.type(screen.getByLabelText(/Type the note ID/), "planning");
  await user.click(screen.getByRole("button", { name: "Remove note" }));
  expect(save).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Confirm" }));
  expect(save).toHaveBeenCalledWith("note-remove", {
    id: "planning",
    confirm: "planning",
    version: "3",
  });
});

it("pins a note without renewing its archive timer", async () => {
  const { user, save } = open();
  await user.click(screen.getByRole("button", { name: "Pin" }));
  expect(save).toHaveBeenCalledWith("note-pin", {
    id: "planning",
    pinned: "true",
    version: "3",
  });
});
