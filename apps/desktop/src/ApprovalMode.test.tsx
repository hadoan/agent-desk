import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { ApprovalMode } from "./ApprovalMode";
import { emptySnapshot } from "./fixtures";
import type { ApprovalMode as Mode } from "./generated";

afterEach(cleanup);
function card(mode: Mode) {
  const save = vi.fn(async () => {});
  const s = emptySnapshot();
  s.policy = { ...s.policy, mode, version: 4 };
  render(<ApprovalMode s={s} save={save} />);
  return { save, user: userEvent.setup() };
}

it("asks twice before relaxing and repeats the mode as its confirmation", async () => {
  const { save, user } = card("manual");
  expect(screen.getByRole("button", { name: "Change mode" })).toHaveProperty(
    "disabled",
    true,
  );
  await user.click(screen.getByRole("radio", { name: /^Auto/ }));
  await user.click(screen.getByRole("button", { name: "Change mode" }));
  expect(save).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Confirm" }));
  expect(save).toHaveBeenCalledWith("approval-mode", {
    mode: "auto",
    version: "4",
    confirm: "auto",
  });
});

it("returns to a stricter mode in one step without a confirmation", async () => {
  const { save, user } = card("auto");
  await user.click(screen.getByRole("radio", { name: /^Manual/ }));
  await user.click(screen.getByRole("button", { name: "Change mode" }));
  expect(save).toHaveBeenCalledWith("approval-mode", {
    mode: "manual",
    version: "4",
  });
});

it("drops a pending confirmation when another mode is picked", async () => {
  const { save, user } = card("manual");
  await user.click(screen.getByRole("radio", { name: /^Auto/ }));
  await user.click(screen.getByRole("button", { name: "Change mode" }));
  await user.click(screen.getByRole("radio", { name: /^Plan/ }));
  expect(screen.queryByRole("button", { name: "Confirm" })).toBeNull();
  expect(save).not.toHaveBeenCalled();
});
