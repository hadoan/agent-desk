import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { BrowserBoard, BrowserProfileView } from "./generated";
import { Browser, BrowserProfiles } from "./Browser";

const read = vi.hoisted(() => vi.fn());
const call = vi.hoisted(() => vi.fn());
vi.mock("./api", () => ({ useRead: read, call }));
afterEach(() => {
  cleanup();
  read.mockReset();
  call.mockReset();
});

const SECRET = "typed-secret-marker";
function profile(
  live: Partial<BrowserProfileView["live"]>,
): BrowserProfileView {
  return {
    id: "p1",
    name: "Shop",
    origins: ["https://shop.example.com"],
    account: "ada",
    check_url: "https://shop.example.com/whoami",
    check_selector: "",
    check_pointer: "/account",
    start: "https://shop.example.com/",
    revision: 3,
    live: {
      open: true,
      owner: "human",
      generation: 4,
      private: true,
      verified: false,
      account: "",
      origin: "https://shop.example.com",
      url: "https://shop.example.com/login",
      title: "Sign in",
      attention: "",
      activity: [{ at: 100, text: "Opened in human-only mode" }],
      ...live,
    },
  };
}
function show(item: BrowserProfileView, available = true) {
  const board: BrowserBoard = {
    engine: { pinned: available, available, path: "", sha256: "ab".repeat(32) },
    profiles: [item],
    grants: [],
  };
  const refetch = vi.fn().mockResolvedValue(undefined);
  read.mockImplementation((_workspace: string, [action]: [string]) =>
    action === "browser-profiles"
      ? { data: board, refetch }
      : action === "browser-status"
        ? { data: item, refetch }
        : { data: { objectives: [{ id: "g1", title: "Check orders" }] } },
  );
  call.mockImplementation((_workspace: string, action: string) =>
    Promise.resolve(
      action === "browser-frame"
        ? { data: "", open: false, sequence: 0 }
        : action === "browser-engine"
          ? { sha256: "cd".repeat(32) }
          : { ok: true },
    ),
  );
}
const sent = (action: string) =>
  call.mock.calls
    .filter(([, name]) => name === action)
    .map(([, , args]) => args);

it("keeps sign-in private and sends input only under the current control generation", async () => {
  show(profile({}));
  render(<Browser workspace="demo" />);
  expect(screen.getByText(/Human-only mode/)).toBeTruthy();
  expect(screen.getByText("Account not verified")).toBeTruthy();
  expect(
    screen.getByRole<HTMLButtonElement>("button", {
      name: "Give control to agent",
    }).disabled,
  ).toBe(true);
  const view = screen.getByRole("application", { name: "Browser viewport" });
  for (const key of SECRET) fireEvent.keyDown(view, { key, code: "Key" });
  fireEvent.paste(view, { clipboardData: { getData: () => SECRET } });
  await waitFor(() => expect(sent("browser-input").length).toBeGreaterThan(0));
  for (const args of sent("browser-input")) {
    expect(args.profile).toBe("p1");
    expect(args.generation).toBe("4");
  }
  // Typed text is forwarded only. It never appears in the page or its state.
  expect(document.body.innerHTML).not.toContain(SECRET);
  fireEvent.click(
    screen.getByRole("button", { name: "I have finished signing in" }),
  );
  await waitFor(() =>
    expect(sent("browser-verify")).toEqual([{ profile: "p1" }]),
  );
});

it("gives control only after an explicit confirmation naming the account", async () => {
  show(profile({ verified: true, account: "ada", private: true }));
  render(<Browser workspace="demo" />);
  expect(screen.getByText("Verified account · ada")).toBeTruthy();
  fireEvent.click(
    screen.getByRole("button", { name: "Give control to agent" }),
  );
  expect(sent("browser-control")).toEqual([]);
  expect(
    screen.getByText(
      /The agent will act in this tab as ada.*Public HTTPS browsing across sites/,
    ),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
  await waitFor(() =>
    expect(sent("browser-control")).toEqual([
      { profile: "p1", to: "agent", confirm: "agent" },
    ]),
  );
});

it("blocks human input while the agent has control and offers pause and take over", async () => {
  show(
    profile({ owner: "agent", private: false, verified: true, account: "ada" }),
  );
  render(<Browser workspace="demo" />);
  expect(screen.getByText("The agent has control")).toBeTruthy();
  expect(screen.queryByText(/Human-only mode/)).toBeNull();
  const view = screen.getByRole("application", { name: "Browser viewport" });
  fireEvent.keyDown(view, { key: "a", code: "KeyA" });
  fireEvent.mouseDown(view, { clientX: 5, clientY: 5 });
  fireEvent.click(screen.getByRole("button", { name: "Take over" }));
  await waitFor(() =>
    expect(sent("browser-control")).toEqual([{ profile: "p1", to: "human" }]),
  );
  expect(sent("browser-input")).toEqual([]);
  fireEvent.click(screen.getByRole("button", { name: "Pause" }));
  await waitFor(() =>
    expect(sent("browser-control")[1]).toEqual({ profile: "p1", to: "pause" }),
  );
});

it("resumes only with confirmation and confirms before deleting local data", async () => {
  show(
    profile({
      owner: "paused",
      private: false,
      attention: "Sign in again to continue. The task is kept.",
    }),
  );
  render(<Browser workspace="demo" />);
  expect(screen.getByRole("alert").textContent).toContain("Sign in again");
  fireEvent.click(screen.getByRole("button", { name: "Resume" }));
  expect(sent("browser-control")).toEqual([]);
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  fireEvent.click(screen.getByRole("button", { name: "Clear local session" }));
  expect(sent("browser-clear")).toEqual([]);
  expect(screen.getByText(/does not sign you out on the website/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
  await waitFor(() =>
    expect(sent("browser-clear")).toEqual([{ profile: "p1", confirm: "p1" }]),
  );
  fireEvent.click(screen.getByRole("button", { name: "Revoke access" }));
  await waitFor(() =>
    expect(sent("browser-revoke")).toEqual([{ profile: "p1" }]),
  );
});

it("explains a missing engine without blocking the rest of the page", () => {
  show(profile({ open: false, owner: "none", private: false }), false);
  render(<Browser workspace="demo" />);
  expect(screen.getByRole("alert").textContent).toContain(
    "Handoffs keep working",
  );
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Open" }).disabled,
  ).toBe(true);
  expect(sent("browser-frame")).toEqual([]);
});

it("pins an engine only after showing its digest and edits a profile at its revision", async () => {
  show(profile({ open: false, owner: "none", private: false }), false);
  render(<BrowserProfiles workspace="demo" />);
  fireEvent.change(screen.getByLabelText("Path to obscura.exe"), {
    target: { value: "C:\\engine\\obscura.exe" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Compute SHA-256" }));
  await screen.findByText("cd".repeat(32));
  expect(sent("browser-engine")).toEqual([{ path: "C:\\engine\\obscura.exe" }]);
  fireEvent.click(
    screen.getByRole("button", {
      name: "Pin this engine after comparing the digest",
    }),
  );
  await waitFor(() =>
    expect(sent("browser-engine")[1]).toEqual({
      path: "C:\\engine\\obscura.exe",
      confirm: "cd".repeat(32),
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Edit" }));
  fireEvent.change(screen.getByLabelText("Expected account"), {
    target: { value: "bob" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(sent("browser-profile")).toHaveLength(1));
  expect(sent("browser-profile")[0]).toMatchObject({
    id: "p1",
    revision: "3",
    account: "bob",
    origins: "https://shop.example.com",
  });
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  expect(sent("browser-profile-remove")).toEqual([]);
  fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
  await waitFor(() =>
    expect(sent("browser-profile-remove")).toEqual([
      { id: "p1", revision: "3", confirm: "p1" },
    ]),
  );
});
