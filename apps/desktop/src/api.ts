import { invoke } from "@tauri-apps/api/core";
import { useQuery } from "@tanstack/react-query";
import {
  faultCodes,
  faultMessages,
  type DeskCommand,
  type Fault,
  type Responses,
  type Skill,
  type TeamResponses,
} from "./generated";
export type { Flow, Post, SpendTotals } from "./generated";
export type Snapshot = Responses["state"];
export function skillStatus(s: Snapshot, skill: Skill) {
  if (skill.reviewed)
    return s.snapshotPins?.[skill.id] === skill.digest
      ? "Offline snapshot"
      : "reviewed";
  const history = s.reviewedSkills?.[skill.id];
  return Array.isArray(history) && history.includes(skill.digest)
    ? "Previously approved"
    : "unreviewed";
}
// Distribute over the generated union so an action and its arguments always
// travel together, including through save wrappers and deferred query calls.
type CommandTuple<T> = T extends DeskCommand
  ? [action: T["action"], args: T["args"]]
  : never;
export type Command = CommandTuple<DeskCommand>;
export type CommandArgs<A extends DeskCommand["action"]> = Extract<
  DeskCommand,
  { action: A }
>["args"];
type Reply<C extends Command> = C extends [
  "team-call",
  infer A extends CommandArgs<"team-call">,
]
  ? TeamResponses[A["operation"]]
  : Responses[C[0]];

// Keep inferred literal arguments narrow, without letting extra fields sneak
// through generic inference (including objects passed via a variable).
type ExtraKeys<C extends Command> = C extends [
  infer A extends DeskCommand["action"],
  infer P,
]
  ? Exclude<
      keyof P,
      keyof (A extends "team-call"
        ? Extract<CommandArgs<A>, Pick<P, keyof P & "operation">>
        : CommandArgs<A>)
    >
  : never;
type Exact<C extends Command> = [ExtraKeys<C>] extends [never]
  ? unknown
  : never;
export function entries<T>(map: Record<string, T | undefined>) {
  return Object.entries(map).filter(
    (entry): entry is [string, T] => entry[1] !== undefined,
  );
}
async function dispatch<C extends Command>(
  workspace: string,
  [action, args]: C,
): Promise<Reply<C>> {
  try {
    return await invoke<Reply<C>>("desk", { workspace, action, args });
  } catch (error) {
    throw faultInfo(error) ?? new Error("The desktop request failed.");
  }
}
export function call<const C extends Command>(
  workspace: string,
  ...command: C & Exact<C>
) {
  return dispatch<C>(workspace, command);
}
export function useRead<const C extends Command>(
  workspace: string,
  command: C & Exact<C>,
  interval: number | false = false,
  background = false,
) {
  return useQuery<Reply<C>, Fault | Error>({
    queryKey: [workspace, ...command],
    queryFn: () => dispatch<C>(workspace, command),
    refetchInterval: interval,
    refetchIntervalInBackground: background,
    retry: false,
  });
}
export type Save = (...command: Command) => Promise<void>;
export const stamp = (n: number) =>
  new Date(n * 1000).toLocaleString(document.documentElement.lang, {
    dateStyle: "medium",
    timeStyle: "short",
  });
function hasText<K extends string>(
  fields: Record<string, FormDataEntryValue | null>,
  names: K[],
): fields is Record<K, string> {
  return names.every((name) => typeof fields[name] === "string");
}
// Send only declared controls. An absent input, duplicate, or file must never
// silently become a command argument.
export function values(form: HTMLFormElement) {
  const data = new FormData(form);
  return <K extends string>(...names: K[]): Record<K, string> => {
    const fields = Object.fromEntries(
      names.map((name) => {
        const entries = data.getAll(name);
        return [name, entries.length === 1 ? entries[0] : null] as const;
      }),
    );
    if (!hasText(fields, names)) throw new Error("Invalid form fields");
    return fields;
  };
}
export type Fields = ReturnType<typeof values>;
const referencePattern =
  /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
// IPC errors can also originate in the desktop bridge. Never render an
// arbitrary rejected object, stack trace or untrusted correlation string.
export function faultInfo(error: unknown): Fault | undefined {
  if (
    !error ||
    typeof error !== "object" ||
    Object.keys(error).length !== 4 ||
    !["version", "code", "message", "correlation"].every((key) =>
      Object.hasOwn(error, key),
    ) ||
    !("version" in error) ||
    error.version !== 1 ||
    !("code" in error) ||
    !("message" in error) ||
    typeof error.message !== "string" ||
    !error.message.trim() ||
    !("correlation" in error) ||
    typeof error.correlation !== "string" ||
    !referencePattern.test(error.correlation)
  )
    return undefined;
  const code = faultCodes.find((candidate) => candidate === error.code);
  if (!code || faultMessages[code] !== error.message) return undefined;
  return {
    version: 1,
    code,
    message: error.message,
    correlation: error.correlation,
  };
}
export function problem(error: unknown) {
  return typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : (faultInfo(error)?.message ?? "The desktop request failed.");
}
