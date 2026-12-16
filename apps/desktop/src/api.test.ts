import { expect, expectTypeOf, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { DeskCommand, Request, TeamOperation } from "./generated";
import {
  call,
  values,
  type Command,
  type CommandArgs,
  type Save,
  type useRead,
} from "./api";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

type AsObject<T extends Command> = T extends Command
  ? { action: T[0]; args: T[1] }
  : never;

it("preserves every generated action and argument pair through shared helpers", () => {
  expectTypeOf<AsObject<Command>>().toEqualTypeOf<DeskCommand>();
  expectTypeOf<Parameters<Save>>().toEqualTypeOf<Command>();
  expectTypeOf<Parameters<typeof useRead>[1]>().toEqualTypeOf<Command>();
  expectTypeOf<Parameters<typeof call>>().toEqualTypeOf<[string, ...Command]>();
  expectTypeOf<["doctor", { id: string }]>().not.toMatchTypeOf<Command>();
  expectTypeOf<
    ["decide", { id: string; decision: string }]
  >().not.toMatchTypeOf<Command>();
  expectTypeOf<
    ["local-slot-grant", { id: string; module: string }]
  >().not.toMatchTypeOf<Command>();
  expectTypeOf<
    ["missing-command", Record<string, never>]
  >().not.toMatchTypeOf<Command>();
});

it("passes the exact workspace envelope to the desktop bridge", async () => {
  const request = {
    workspace: "demo",
    action: "next",
    args: { id: "daily" },
  } satisfies Request;
  await call(request.workspace, request.action, request.args);
  expect(invoke).toHaveBeenCalledWith("desk", request);
});

it("binds the shared team operation to the enrolled device", () => {
  type TeamRequest = CommandArgs<"team-call">;
  expectTypeOf<TeamRequest>().toEqualTypeOf<
    { device: string } & TeamOperation
  >();
  expectTypeOf<{
    device: string;
    operation: "complete";
    task: string;
  }>().not.toMatchTypeOf<TeamRequest>();
  expectTypeOf<{
    device: string;
    operation: "post_confirm";
    id: string;
    live: string;
  }>().not.toMatchTypeOf<TeamRequest>();
  expectTypeOf<{ operation: "health" }>().not.toMatchTypeOf<TeamRequest>();
});

it("selects only declared text fields and rejects ambiguous or missing controls", () => {
  const form = document.createElement("form");
  form.innerHTML =
    '<input name="name" value="Example"><input name="notes"><input name="hidden" value="ignore"><input name="duplicate"><input name="duplicate"><input type="file" name="file">';
  const pick = values(form);
  expect(pick("name", "notes")).toEqual({ name: "Example", notes: "" });
  for (const invalid of ["missing", "duplicate", "file"])
    expect(() => pick(invalid)).toThrow("Invalid form fields");
});
