import { expect, expectTypeOf, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import {
  faultCodes,
  type DeskCommand,
  type Request,
  type TeamOperation,
  type Responses,
  type TeamResponses,
  type Fault,
} from "./generated";
import { faultFixture } from "./fixtures";
import {
  call,
  values,
  type Command,
  type CommandArgs,
  type Save,
  useRead,
  faultInfo,
} from "./api";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

type AsObject<T extends Command> = T extends Command
  ? { action: T[0]; args: T[1] }
  : never;

it("infers exact query, command and nested team replies from their request", () => {
  const query = () => useRead("demo", ["state", {}]);
  expectTypeOf(query)
    .returns.toHaveProperty("data")
    .toEqualTypeOf<Responses["state"] | undefined>();
  expectTypeOf(query)
    .returns.toHaveProperty("error")
    .toEqualTypeOf<Fault | Error | null>();
  const next = () => call("demo", "next", { id: "s" });
  const lease = () =>
    call("demo", "team-call", {
      device: "dev",
      operation: "lease",
      task: "t1",
    });
  expectTypeOf(next).returns.toEqualTypeOf<Promise<Responses["next"]>>();
  expectTypeOf(lease).returns.toEqualTypeOf<Promise<TeamResponses["lease"]>>();
  expectTypeOf<keyof Responses>().toEqualTypeOf<DeskCommand["action"]>();
  expectTypeOf<keyof TeamResponses>().toEqualTypeOf<
    TeamOperation["operation"]
  >();
  type Unexpected = ["history", { before: string; token: string }];
  type WrongOperation = [
    "team-call",
    { device: string; operation: "health"; lease: string },
  ];
  expectTypeOf<Parameters<typeof useRead<Unexpected>>[1]>().toBeNever();
  expectTypeOf<Parameters<typeof call<WrongOperation>>[1]>().toBeNever();
});
it("uses the reviewed v1 error text and a canonical v4 correlation", async () => {
  for (const code of faultCodes) {
    const fault = faultFixture(code);
    expect(faultInfo(fault)).toEqual(fault);
  }
  const fault = faultFixture("storage");
  vi.mocked(invoke).mockRejectedValueOnce(fault);
  await expect(call("sample", "state", {})).rejects.toEqual(fault);
  for (const value of [
    "private path",
    new Error("private path"),
    { ...fault, version: 2 },
    { ...fault, code: "unrecognized" },
    { ...fault, diagnostic: "private path" },
    { ...fault, message: "private path" },
    { ...fault, correlation: "private path" },
    { ...fault, correlation: fault.correlation.replace("-41", "-51") },
  ]) {
    vi.mocked(invoke).mockRejectedValueOnce(value);
    await expect(call("sample", "state", {})).rejects.toThrow(
      "The desktop request failed.",
    );
  }
});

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
