import { invoke } from "@tauri-apps/api/core";
import { useQuery } from "@tanstack/react-query";
import type { ProviderCommand, Skill, State } from "./generated";
export type Args = Record<string, string>;
export interface Step {
  failures?: string[];
  when: string;
  id: string;
  title: string;
  actor: string;
  after: string[];
  gate: boolean;
  status: string;
  evidence: string;
}
export interface Flow {
  id: string;
  name: string;
  steps: Step[];
  status: string;
  revision: number;
}
export interface Post {
  history: {
    actor: string;
    at: number;
    revision: number;
    fingerprint: string;
    status: string;
  }[];
  revisions?: {
    revision: number;
    copy: string;
    destination: string;
    live: string;
    expires: number;
    fingerprint: string;
  }[];
  team?: {
    submitted_by: string;
    confirmed_by: string;
    edited_by: string;
    recorded_by: string;
    withdrawn: boolean;
  } | null;
  id: string;
  title: string;
  copy: string;
  destination: string;
  evidence: string;
  live: string;
  receipt: string;
  status: string;
  fingerprint: string;
  revision: number;
  expires: number;
  qualified: number | null;
}
export type SpendTotals = {
  monthly: string;
  per_run: string;
  remaining: string;
  held: string;
  known: string;
  spent: string | null;
  unknown: string;
  paused: boolean;
  alert: boolean;
  alert_percent: number;
  effective_remaining?: string;
  effective_per_run?: string;
  exceeded_bound: boolean;
};
export type Transmission = {
  provider: string;
  model: string;
  destination: string;
  scheduled: boolean;
  fingerprint: string;
  at: number;
  outcome: string;
  received_bytes?: number;
};
export type Snapshot = State & {
  localGrants?: Record<string, { due: number; model: string; agent: string }>;
  retention?: Record<string, { days: number; until: number }>;
  review_dates?: Record<string, string>;
  note_versions?: Record<string, number>;
  connections?: Record<
    string,
    { provider: string; model: string; revision?: string }
  >;
  transmissions?: Record<string, Transmission>;
  spend?: {
    configured: boolean;
    month?: string;
    currency?: string;
    workspace?: SpendTotals;
    roles?: Record<string, SpendTotals>;
  };
  manifests?: Record<string, { mode: string }>;
  skillBindings?: Record<string, string>;
  snapshotPins?: Record<string, string>;
  reviewedSkills?: Record<string, string[]>;
  skillChecks?: {
    id: string;
    digest: string;
    run: string;
    base: string;
    input: string;
    expected: string;
    passed: boolean;
  }[];
  attempts?: {
    run: string;
    number: number;
    started: number;
    ended: number | null;
    outcome: string;
    runtime?: string;
    cost?: string | null;
    tokens?: number | null;
    skill_digest: string;
  }[];
  grants?: Args;
  board: { flows: Flow[]; posts: Post[] };
};
export type Start = { utc: number; local: string; brief: boolean };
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
export type Adapter = {
  id: string;
  label: string;
  mode: string;
  detail: string;
};
export function call<T>(workspace: string, action: string, args: Args = {}) {
  return invoke<T>("desk", { workspace, action, args });
}
type CommandTuple<T> = T extends ProviderCommand
  ? [T["action"], T["args"]]
  : never;
export function callProvider<T>(
  workspace: string,
  ...[action, args]: CommandTuple<ProviderCommand>
) {
  return call<T>(workspace, action, args);
}
export function useRead<T>(
  workspace: string,
  action: string,
  args: Args = {},
  interval: number | false = false,
  background = false,
) {
  return useQuery({
    queryKey: [workspace, action, args],
    queryFn: () => call<T>(workspace, action, args),
    refetchInterval: interval,
    refetchIntervalInBackground: background,
    retry: false,
  });
}
export type Save = (action: string, args?: Args) => Promise<void>;
export const stamp = (n: number) =>
  new Date(n * 1000).toLocaleString(document.documentElement.lang, {
    dateStyle: "medium",
    timeStyle: "short",
  });
export const values = (form: HTMLFormElement) =>
  Object.fromEntries(new FormData(form)) as Args;
export function problem(error: unknown) {
  return typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : JSON.stringify(error);
}
