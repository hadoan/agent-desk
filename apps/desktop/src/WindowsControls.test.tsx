import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { WindowsControls } from "./WindowsControls";
import { faultFixture } from "./fixtures";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.setConfig({ testTimeout: 30000 });
const ipc = vi.mocked(invoke);
const off = {
  shortcut: "off",
  active: false,
  shortcutAvailable: true,
  startup: "off",
  cancelled: false,
};
function fixture() {
  const user = userEvent.setup();
  render(<WindowsControls />);
  const expand = () => user.click(screen.getByText("Windows controls"));
  const click = async (name: string) =>
    user.click(await screen.findByRole("button", { name }, { timeout: 8000 }));
  return { user, expand, click };
}
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});
describe("Windows device controls", () => {
  it("reads preferences only when opened and keeps a working shortcut on collision", async () => {
    const { user, expand, click } = fixture();
    expect(ipc).not.toHaveBeenCalled();
    ipc.mockResolvedValueOnce({
      ...off,
      shortcut: "Ctrl+Shift+F9",
      active: true,
    });
    await expand();
    const list = await screen.findByLabelText("Global shortcut");
    expect(ipc).toHaveBeenCalledWith("desk", {
      workspace: "",
      action: "desktop-settings",
      args: {},
    });
    await user.selectOptions(list, "Ctrl+Shift+F10");
    const fault = faultFixture("shortcut_conflict");
    ipc.mockRejectedValueOnce(fault);
    await click("Save");
    expect(screen.getByRole("alert").textContent).toContain(
      "Shortcut already in use",
    );
    expect(screen.getByText(fault.correlation)).toBeTruthy();
    expect(screen.getByText("Global shortcut · Ctrl+Shift+F9")).toBeTruthy();
    expect(ipc).toHaveBeenLastCalledWith("desk", {
      workspace: "",
      action: "desktop-shortcut",
      args: { key: "Ctrl+Shift+F10" },
    });
    await user.selectOptions(list, "off");
    ipc.mockResolvedValueOnce(off);
    await click("Save");
    expect(screen.getByText("Global shortcut · Off")).toBeTruthy();
  });
  it("offers a retry when a saved shortcut was unavailable at launch", async () => {
    const { expand, click } = fixture();
    ipc.mockResolvedValueOnce({ ...off, shortcut: "Ctrl+Shift+F11" });
    await expand();
    ipc.mockResolvedValueOnce({
      ...off,
      shortcut: "Ctrl+Shift+F11",
      active: true,
    });
    await click("Retry");
    expect(screen.getByText("Global shortcut · Ctrl+Shift+F11")).toBeTruthy();
  });
  it("respects cancelled native startup confirmation and does not provide commands or paths", async () => {
    const { expand, click } = fixture();
    ipc.mockResolvedValueOnce(off);
    await expand();
    ipc.mockResolvedValueOnce({ ...off, cancelled: true });
    await click("Register startup");
    expect(screen.getByText("Nothing changed")).toBeTruthy();
    expect(ipc).toHaveBeenLastCalledWith("desk", {
      workspace: "",
      action: "desktop-startup",
      args: { enabled: "true", language: "en" },
    });
    ipc.mockResolvedValueOnce({ ...off, startup: "registered" });
    await click("Register startup");
    expect(screen.getByText("Registered for this Windows user")).toBeTruthy();
    ipc.mockResolvedValueOnce(off);
    await click("Remove startup registration");
    expect(ipc).toHaveBeenLastCalledWith("desk", {
      workspace: "",
      action: "desktop-startup",
      args: { enabled: "false", language: "en" },
    });
  });
  it("does not offer to overwrite an unrelated startup entry", async () => {
    const { expand } = fixture();
    ipc.mockResolvedValueOnce({ ...off, startup: "conflict" });
    await expand();
    expect(
      await screen.findByText("Startup entry belongs to another installation"),
    ).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Register startup" }),
    ).toBeNull();
    expect(
      screen.queryByRole("button", { name: "Remove startup registration" }),
    ).toBeNull();
    expect(ipc).toHaveBeenCalledTimes(1);
  });
});
