import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { HandoffCard } from "./generated";
import { Handoffs } from "./Handoffs";

const read = vi.hoisted(() => vi.fn());
const openLink = vi.hoisted(() => vi.fn());
vi.mock("./api", () => ({ useRead: read, call: openLink }));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  read.mockReset();
  openLink.mockReset();
});
const card: HandoffCard = {
  id: "card-a",
  revision: 2,
  run: "run-a",
  agent: "editor",
  title: "A reply",
  text: "Original text",
  reference: "https://example.org/rules",
  destination: "Local",
  reason: "",
  status: "pending",
  updated: 100,
  fingerprint: "source",
};
function records(item: HandoffCard) {
  read.mockReturnValue({ data: { items: [item], total: 1 } });
}
it("copies only the reply on explicit request and opens its exact parent", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
  const save = vi.fn();
  records({
    ...card,
    destination: "https://www.reddit.com/r/demo/comments/thread/topic/",
    reason: "Not public",
  });
  render(<Handoffs workspace="demo" save={save} />);
  expect(writeText).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Copy and open Reddit" }));
  await screen.findByText(/Press Ctrl\+V/);
  expect(writeText).toHaveBeenCalledExactlyOnceWith(card.text);
  expect(openLink).toHaveBeenCalledExactlyOnceWith("demo", "handoffs-open", {
    id: card.id,
    revision: "2",
    field: "destination",
  });
  expect(save).not.toHaveBeenCalled();
});
it("offers the engine-selected composer only for the saved revision", () => {
  const item = { ...card, destination: "https://x.com/desk/status/876" };
  read.mockReturnValue({
    data: { items: [item], total: 1, composers: { [card.id]: "x-reply" } },
  });
  const save = vi.fn();
  render(<Handoffs workspace="demo" save={save} />);
  expect(openLink).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Prefill X reply" }));
  expect(openLink).toHaveBeenCalledWith("demo", "handoffs-open", {
    id: card.id,
    revision: "2",
    field: "compose",
  });
  fireEvent.change(screen.getByLabelText("Draft text"), {
    target: { value: "Modified" },
  });
  expect(screen.queryByRole("button", { name: "Prefill X reply" })).toBeNull();
  expect(save).not.toHaveBeenCalled();
});
it("drags only the latest reply text and never treats a Reddit thread as a new post", () => {
  records({
    ...card,
    destination: "https://www.reddit.com/r/demo/comments/abc/topic/",
    reason: "Private note",
  });
  const save = vi.fn();
  render(<Handoffs workspace="demo" save={save} />);
  expect(screen.queryByText("Prefill Reddit post")).toBeNull();
  fireEvent.change(screen.getByLabelText("Draft text"), {
    target: { value: "Đổi ý & review 🪴" },
  });
  const dataTransfer = {
    clearData: vi.fn(),
    setData: vi.fn(),
    effectAllowed: "",
  };
  fireEvent.dragStart(screen.getByText("Drag draft"), { dataTransfer });
  expect(dataTransfer.setData).toHaveBeenCalledExactlyOnceWith(
    "text/plain",
    "Đổi ý & review 🪴",
  );
  expect(dataTransfer.effectAllowed).toBe("copyMove");
  expect(save).not.toHaveBeenCalled();
  expect(openLink).not.toHaveBeenCalled();
});
it.each(["https://example.org/thread", "Manual channel"])(
  "allows a blank report link for %s",
  async (destination) => {
    const save = vi.fn();
    read.mockImplementation((_workspace, [action]) =>
      action === "objectives"
        ? {
            data: {
              objectives: [
                {
                  id: "goal",
                  lead: "chief",
                  title: "New customers",
                  status: "active",
                  steps: [{ run_id: card.run }],
                },
              ],
            },
          }
        : { data: { items: [{ ...card, destination }], total: 1 } },
    );
    render(<Handoffs workspace="demo" save={save} />);
    fireEvent.click(screen.getByText("I posted this"));
    const field = await screen.findByLabelText(
      /Public link to your post or reply/,
    );
    expect((field as HTMLInputElement).value).toBe(
      destination.startsWith("https://") ? destination : "",
    );
    fireEvent.change(field, { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: "Review report" }));
    fireEvent.click(
      screen.getByRole("button", { name: "Confirm and notify team" }),
    );
    expect(save).toHaveBeenCalledWith("handoffs-report", {
      id: card.id,
      revision: "2",
      objective: "goal",
      text: card.text,
      note: "",
      confirm: "posted",
    });
  },
);
it("opens only a saved field, and confirms the real post before notifying the team", async () => {
  const save = vi.fn();
  const ready = {
    ...card,
    status: "hold",
    destination: "https://example.org/thread",
    reference: "https://example.org/rules/ · review ABC",
  };
  read.mockImplementation((_workspace, [action]) =>
    action === "objectives"
      ? {
          data: {
            objectives: [
              {
                id: "goal",
                lead: "chief",
                title: "New customers",
                status: "active",
                steps: [{ run_id: card.run }],
              },
            ],
          },
        }
      : { data: { items: [ready], total: 1 } },
  );
  render(<Handoffs workspace="demo" save={save} />);
  expect(openLink).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: /Open destination/ }));
  fireEvent.click(screen.getByRole("button", { name: /Open reference/ }));
  expect(openLink).toHaveBeenLastCalledWith("demo", "handoffs-open", {
    id: card.id,
    revision: "2",
    field: "reference",
  });
  fireEvent.click(screen.getByText("I posted this"));
  const permalink = await screen.findByLabelText(
    "Public link to your post or reply (optional)",
  );
  expect((permalink as HTMLInputElement).value).toBe(ready.destination);
  expect(permalink.hasAttribute("required")).toBe(false);
  fireEvent.change(permalink, {
    target: { value: "https://example.org/reply/9" },
  });
  fireEvent.change(screen.getByLabelText("Exact text you posted"), {
    target: { value: "Posted version" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review report" }));
  expect(save).not.toHaveBeenCalled();
  expect(screen.getByText(/chief, editor/)).toBeTruthy();
  fireEvent.click(
    screen.getByRole("button", { name: "Confirm and notify team" }),
  );
  expect(save).toHaveBeenCalledWith("handoffs-report", {
    id: card.id,
    revision: "2",
    objective: "goal",
    permalink: "https://example.org/reply/9",
    text: "Posted version",
    note: "",
    confirm: "posted",
  });
});
it("shows the receipt without allowing a second report or opening unsafe text", () => {
  records({
    ...card,
    status: "posted",
    destination: "javascript:alert(1)",
    posted: {
      objective: "goal",
      recipients: ["chief", "editor"],
      permalink: "https://example.org/p/2",
      text: "Final wording",
      note: "",
      at: 55,
    },
  });
  render(<Handoffs workspace="demo" save={vi.fn()} />);
  expect(screen.getByText("Final wording")).toBeTruthy();
  expect(screen.queryByText("I posted this")).toBeNull();
  expect(screen.queryByRole("button", { name: /Open destination/ })).toBeNull();
  expect(
    screen.getByRole("button", { name: /Open published post/ }),
  ).toBeTruthy();
});
it("loads the source only on request and flags a changed fingerprint", async () => {
  read.mockImplementation((_workspace, [action]) =>
    action === "state"
      ? {
          data: {
            runs: [
              { id: card.run, fingerprint: "new", text: "Updated source" },
            ],
          },
        }
      : { data: { items: [card], total: 1 } },
  );
  render(<Handoffs workspace="demo" save={vi.fn()} />);
  expect(read.mock.calls.some(([, command]) => command[0] === "state")).toBe(
    false,
  );
  fireEvent.click(screen.getByText(/Source run/));
  expect(await screen.findByText("Updated source")).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toContain("Source changed");
  expect(screen.getByDisplayValue(card.text)).toBeTruthy();
});
it("holds an edited working copy with a reason and a pinned revision", () => {
  const save = vi.fn();
  records(card);
  render(<Handoffs workspace="demo" save={save} />);
  expect(screen.getByDisplayValue("Original text")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Draft text"), {
    target: { value: "Edited" },
  });
  fireEvent.change(screen.getByLabelText("Status"), {
    target: { value: "hold" },
  });
  const submit = screen.getByRole("button", { name: "Save handoff" });
  expect(submit.hasAttribute("disabled")).toBe(true);
  fireEvent.change(screen.getByLabelText("Review note"), {
    target: { value: "Check rules" },
  });
  fireEvent.click(submit);
  expect(save).toHaveBeenCalledWith("handoffs-update", {
    id: "card-a",
    revision: "2",
    title: card.title,
    text: "Edited",
    reference: card.reference,
    destination: "Local",
    reason: "Check rules",
    status: "hold",
  });
});
it("keeps local work through a concurrent revision and prevents a stale write", () => {
  const save = vi.fn();
  records(card);
  const view = <Handoffs workspace="demo" save={save} />;
  const { rerender } = render(view);
  fireEvent.change(screen.getByLabelText("Draft text"), {
    target: { value: "My draft" },
  });
  records({ ...card, revision: 3, text: "From CLI" });
  rerender(<Handoffs workspace="demo" save={save} />);
  expect(screen.getByRole("alert").textContent).toContain("newer revision");
  expect(screen.getByDisplayValue("My draft")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Save handoff" }));
  expect(save).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Discard edits" }));
  expect(screen.getByDisplayValue("From CLI")).toBeTruthy();
});
it("filters by status and collapses skipped work without executing source markup", () => {
  records({ ...card, status: "skipped", reason: "<script>skip</script>" });
  render(<Handoffs workspace="demo" save={vi.fn()} />);
  fireEvent.click(screen.getByRole("button", { name: "skipped" }));
  expect(read).toHaveBeenLastCalledWith("demo", [
    "handoffs-list",
    { status: "skipped", offset: "0" },
  ]);
  expect(
    screen.getByText(/<script>skip/, { selector: "summary" }).closest("details")
      ?.open,
  ).toBe(false);
});
