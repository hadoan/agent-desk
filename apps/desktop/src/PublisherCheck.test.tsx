import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Editor } from "./Editor";
import { emptySnapshot, faultFixture } from "./fixtures";
import { Locale, type Language } from "./i18n";
import type { PublisherProof } from "./generated";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const ipc = vi.mocked(invoke);
const network = vi.fn(() => {
  throw Error("No network in signature checks");
});
beforeEach(() => vi.stubGlobal("fetch", network));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  expect(network).not.toHaveBeenCalled();
  vi.resetAllMocks();
});

const claims = {
  publisher: "demo-press",
  version: "1.2.3",
  name: "check-list",
  digest: "1".repeat(64),
};
const proof: PublisherProof = { ...claims, key_fingerprint: "b".repeat(64) };
const archive = "D:\\samples\\signed.adskill";
const manifest = JSON.stringify(
  { schema: 1, ...claims, signature: "3".repeat(128) },
  null,
  2,
);
const key = "a".repeat(64);
const change = (field: HTMLElement, value: string) =>
  fireEvent.change(field, { target: { value } });
function fixture() {
  const save = vi.fn();
  const panel = (workspace: string, language: Language = "en") => (
    <Locale.Provider value={language}>
      <Editor
        workspace={workspace}
        panel={{ kind: "skill" }}
        s={emptySnapshot()}
        open={vi.fn()}
        save={save}
      />
    </Locale.Provider>
  );
  const { rerender } = render(panel("north"));
  fireEvent.click(screen.getByText("Check publisher signature offline"));
  const path = screen.getByLabelText("Archive path (.adskill)");
  const json = screen.getByLabelText(/Signed JSON manifest/);
  const pin = screen.getByLabelText(/Trusted Ed25519 public key/);
  change(path, archive);
  change(json, manifest);
  change(pin, key);
  return {
    save,
    path,
    json,
    pin,
    verify: () =>
      fireEvent.click(screen.getByRole("button", { name: "Verify signature" })),
    update: (workspace: string, language?: Language) =>
      rerender(panel(workspace, language)),
  };
}
it("keeps proof separate from import and binds the later import to the archive and verified digest", async () => {
  const { verify, save } = fixture();
  expect(ipc).not.toHaveBeenCalled();
  expect(screen.getByText(/Never enter a private key/)).toBeTruthy();
  ipc.mockResolvedValueOnce(proof);
  verify();
  expect(await screen.findByRole("status")).toBeTruthy();
  expect(ipc).toHaveBeenCalledExactlyOnceWith("desk", {
    workspace: "north",
    action: "verify-publisher",
    args: { archive, manifest, public_key: key },
  });
  for (const field of Object.values(proof))
    expect(screen.getByText(field)).toBeTruthy();
  expect(save).not.toHaveBeenCalled();
  const submit = screen.getByRole("button", {
    name: "Import verified copy for review",
  });
  fireEvent.click(submit);
  expect(save).not.toHaveBeenCalled();
  change(screen.getByLabelText("Skill ID for import"), "release");
  fireEvent.click(submit);
  expect(save).toHaveBeenCalledExactlyOnceWith("skill", {
    id: "release",
    archive,
    manifest,
    public_key: key,
    expected_digest: proof.digest,
  });
  expect(screen.queryByRole("status")).toBeNull();
  expect(ipc).toHaveBeenCalledTimes(1);
});
it("rejects uppercase or short keys and checks UTF-8 bytes before IPC", () => {
  const { verify, pin, json } = fixture();
  for (const value of [key.toUpperCase(), key.slice(1)]) {
    change(pin, value);
    verify();
    expect(screen.getByRole("alert").textContent).toContain("64 lowercase");
  }
  change(pin, key);
  change(json, "é".repeat(1025));
  verify();
  expect(screen.getByRole("alert").textContent).toContain("UTF-8");
  expect(ipc).not.toHaveBeenCalled();
});
it("binds a workspace pin to the current proof, policy revision and typed confirmation", async () => {
  const { verify, save, update } = fixture();
  ipc.mockResolvedValueOnce(proof);
  verify();
  await screen.findByRole("status");
  ipc.mockResolvedValueOnce({ revision: 3, trusted: {}, revoked: [] });
  fireEvent.click(screen.getByRole("button", { name: "Load publisher keys" }));
  const pin = await screen.findByLabelText("Confirm trusted fingerprint");
  const confirm = screen.getAllByLabelText("Workspace ID · north")[0];
  const button = screen.getByRole("button", { name: "Trust publisher" });
  change(pin, proof.key_fingerprint);
  change(confirm, "other");
  fireEvent.click(button);
  expect(save).not.toHaveBeenCalled();
  change(confirm, "north");
  change(pin, key);
  fireEvent.click(button);
  expect(save).not.toHaveBeenCalled();
  change(pin, proof.key_fingerprint);
  fireEvent.click(button);
  expect(save).toHaveBeenCalledExactlyOnceWith("trust-publisher", {
    archive,
    manifest,
    public_key: key,
    publisher: proof.publisher,
    fingerprint: proof.key_fingerprint,
    revision: "3",
    confirm: "north",
  });
  update("south");
  expect(screen.queryByText("Trusted publishers")).toBeNull();
  expect(screen.queryByDisplayValue(proof.key_fingerprint)).toBeNull();
});

it("can explicitly revoke a lost key without the original archive", async () => {
  const { save, update } = fixture();
  ipc.mockResolvedValueOnce({
    revision: 1,
    trusted: { "demo-press": proof.key_fingerprint },
    revoked: [],
  });
  fireEvent.click(screen.getByRole("button", { name: "Load publisher keys" }));
  await screen.findByText("demo-press");
  expect(ipc).toHaveBeenCalledExactlyOnceWith("desk", {
    workspace: "north",
    action: "publisher-keys",
    args: {},
  });
  fireEvent.click(screen.getByText("Revoke a publisher key"));
  const button = screen.getByRole("button", { name: "Revoke key permanently" });
  fireEvent.click(button);
  expect(save).not.toHaveBeenCalled();
  change(screen.getByLabelText("Workspace ID · north"), "north");
  change(screen.getByLabelText("Fingerprint to revoke"), proof.key_fingerprint);
  fireEvent.click(button);
  expect(save).toHaveBeenCalledExactlyOnceWith("revoke-publisher", {
    fingerprint: proof.key_fingerprint,
    revision: "1",
    confirm: "north",
  });
  update("north", "de");
  expect(screen.getByText("Schlüssel dauerhaft widerrufen")).toBeTruthy();
  update("north", "vi");
  expect(screen.getByText("Thu hồi khóa vĩnh viễn")).toBeTruthy();
});
it.each(["path", "json", "pin"] as const)(
  "discards the proof when the %s field changes",
  async (field) => {
    const setup = fixture();
    ipc.mockResolvedValueOnce(proof);
    setup.verify();
    await screen.findByRole("status");
    change(setup[field], "edited");
    expect(screen.queryByRole("status")).toBeNull();
    expect(screen.queryByText("Import verified copy for review")).toBeNull();
    expect(setup.save).not.toHaveBeenCalled();
  },
);
it("ignores a late response even if the original input has been restored", async () => {
  const { verify, path } = fixture();
  let release: (value: PublisherProof) => void;
  const pending = new Promise<PublisherProof>((resolve) => {
    release = resolve;
  });
  ipc.mockReturnValueOnce(pending);
  verify();
  change(path, "other.adskill");
  change(path, archive);
  const fault = faultFixture("invalid_publisher");
  ipc.mockRejectedValueOnce(fault);
  verify();
  await screen.findByText(fault.correlation);
  await act(async () => {
    release(proof);
    await pending;
  });
  expect(screen.queryByRole("status")).toBeNull();
  expect(screen.getByRole("alert").textContent).toContain(fault.message);
});
it("clears publisher inputs and ignores a pending result after changing workspace", async () => {
  const { verify, update, save } = fixture();
  let release: (value: PublisherProof) => void;
  const pending = new Promise<PublisherProof>((resolve) => {
    release = resolve;
  });
  ipc.mockReturnValueOnce(pending);
  verify();
  update("south");
  await act(async () => {
    release(proof);
    await pending;
  });
  expect(screen.queryByRole("status")).toBeNull();
  for (const input of [archive, key, manifest])
    expect(screen.queryByDisplayValue(input)).toBeNull();
  expect(screen.queryByText(proof.digest)).toBeNull();
  expect(save).not.toHaveBeenCalled();
});
it("blocks mismatched claims and localizes the check in both additional languages", async () => {
  const { verify, update, save } = fixture();
  ipc.mockResolvedValueOnce({ ...proof, digest: "c".repeat(64) });
  verify();
  expect((await screen.findByRole("alert")).textContent).toContain(
    "does not match",
  );
  expect(screen.queryByText("Import verified copy for review")).toBeNull();
  expect(save).not.toHaveBeenCalled();
  update("north", "de");
  expect(screen.getByText("Signatur prüfen")).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toContain("passt nicht");
  update("north", "vi");
  expect(screen.getByText("Xác minh chữ ký")).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toContain("không khớp");
});
