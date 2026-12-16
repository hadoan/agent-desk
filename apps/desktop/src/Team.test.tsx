import { afterEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { Team } from "./Team";
import { faultFixture } from "./fixtures";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.setConfig({ testTimeout: 30000 });
const ipc = vi.mocked(invoke);
const device = "d646b2c9-043f-4bc7-b1df-6427dee4efed";
const workspace = "personal";
const task = {
  id: "T1",
  title: "Test task",
  status: "claimed",
  owner: "dev",
  criteria: "Check behavior",
};
const review = {
  id: "R1",
  task: "T1",
  agent: "review",
  runtime: "demo",
  text: "Exact draft",
  destination: "manual",
  fingerprint: "exact-fingerprint",
  expires: 9999999999,
};
function fixture() {
  const screenRoot = render(<Team workspace={workspace} />);
  const user = userEvent.setup();
  const enter = (value: string) =>
    fireEvent.change(screen.getByLabelText("Enrolled device ID"), {
      target: { value },
    });
  const click = async (name: string) =>
    user.click(await screen.findByRole("button", { name }, { timeout: 8000 }));
  return { user, enter, click, screenRoot };
}
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  localStorage.clear();
});
describe("team device", () => {
  it("requires explicit reads and clears team data on device and workspace changes", async () => {
    const { user, enter, click, screenRoot } = fixture();
    await user.click(screen.getByText("Enrollment"));
    enter(device);
    expect(
      screen.getByText("team-" + workspace + "-" + device + ".pem"),
    ).toBeTruthy();
    expect(
      screen.getByText("AgentDesk/team/" + workspace + "/" + device),
    ).toBeTruthy();
    expect(ipc).not.toHaveBeenCalled();
    ipc.mockResolvedValueOnce([task]);
    await click("Load tasks");
    expect(ipc).toHaveBeenCalledWith("desk", {
      workspace,
      action: "team-call",
      args: { device, operation: "tasks" },
    });
    expect(screen.getByText(/Test task/)).toBeTruthy();
    enter("not-a-device");
    expect(screen.queryByText(/Test task/)).toBeNull();
    await click("Load tasks");
    expect(ipc).toHaveBeenCalledTimes(1);
    enter(device);
    screenRoot.rerender(<Team workspace="other" />);
    expect(
      (screen.getByLabelText("Enrolled device ID") as HTMLInputElement).value,
    ).toBe("");
  });
  it("binds review to the displayed destination and fingerprint; revocation discards the queue", async () => {
    const { user, enter, click } = fixture();
    enter(device);
    ipc
      .mockResolvedValueOnce([review])
      .mockRejectedValueOnce(faultFixture("denied"));
    await click("Load reviews");
    await user.click(screen.getByText(/T1 · review/));
    expect(screen.getByText(review.text)).toBeTruthy();
    await click("Approve");
    expect(ipc).toHaveBeenLastCalledWith("desk", {
      workspace,
      action: "team-call",
      args: {
        device,
        operation: "decide",
        id: review.id,
        fingerprint: review.fingerprint,
        decision: "approved",
      },
    });
    expect(screen.getByRole("alert").textContent).toContain("revoked");
    expect(screen.queryByText(review.text)).toBeNull();
  });
  it("never exposes or stores a lease and discards it after one failed completion", async () => {
    const { user, enter, click } = fixture();
    enter(device);
    const lease = "374b6672-5ede-4b1f-ad09-8cd476177e55";
    ipc
      .mockResolvedValueOnce([task])
      .mockResolvedValueOnce({ lease, expires_in: 90 })
      .mockRejectedValueOnce("Team conflict " + lease);
    await click("Load tasks");
    await user.click(screen.getByText(/Test task/));
    await click("Request lease");
    expect(screen.queryByText(new RegExp(lease))).toBeNull();
    await click("Complete");
    expect(ipc).toHaveBeenCalledTimes(2);
    await user.click(screen.getByRole("checkbox"));
    await click("Complete");
    expect(ipc).toHaveBeenLastCalledWith("desk", {
      workspace,
      action: "team-call",
      args: { device, operation: "complete", task: task.id, lease },
    });
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain("stale"),
    );
    expect(document.body.innerHTML).not.toContain(lease);
    expect(localStorage.length).toBe(0);
    expect(screen.queryByRole("button", { name: "Complete" })).toBeNull();
  });
  it("submits a versioned release attestation only after explicit confirmation", async () => {
    const { user, enter, click } = fixture();
    enter(device);
    ipc
      .mockResolvedValueOnce([
        {
          id: "post-1",
          title: "Launch",
          copy: "Evidence",
          revision: 2,
          status: "draft",
          team: { submitted_by: "dev", confirmed_by: "", edited_by: "" },
        },
      ])
      .mockResolvedValueOnce({ ok: true });
    await click("Release queue");
    await user.click(screen.getByText(/Launch · v2/));
    await click("Live confirmation");
    await user.type(screen.getByLabelText(/^Live confirmation/), "Build 22");
    await click("Submit to team");
    expect(ipc).toHaveBeenCalledTimes(1);
    await click("Confirm");
    expect(ipc).toHaveBeenLastCalledWith("desk", {
      workspace,
      action: "team-call",
      args: {
        device,
        operation: "post_confirm",
        id: "post-1",
        revision: "2",
        live: "Build 22",
      },
    });
  });
  it.each([
    ["offline", "Offline"],
    ["invalid_credential", "Credential"],
    ["invalid_certificate", "Certificate"],
    ["stale_lease", "Lease unavailable"],
  ] as const)("handles %s without retrying", async (code, label) => {
    const { enter, click } = fixture();
    enter(device);
    const fault = faultFixture(code);
    ipc.mockRejectedValueOnce(fault);
    await click("Load tasks");
    expect(screen.getByRole("alert").textContent).toContain(label);
    expect(screen.getByText(fault.correlation)).toBeTruthy();
    expect(ipc).toHaveBeenCalledTimes(1);
  });
});
