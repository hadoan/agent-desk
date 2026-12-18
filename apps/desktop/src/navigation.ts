import type {
  Agent,
  Task,
  Run,
  Skill,
  Note,
  Schedule,
  EventRow,
} from "./generated";
import type { Flow, Post } from "./api";
export type Panel =
  | { kind: "agent"; record?: Agent; human?: boolean }
  | { kind: "task"; record?: Task }
  | { kind: "work"; record: Task }
  | { kind: "run"; record: Run }
  | { kind: "skill"; record?: Skill }
  | { kind: "note"; record?: Note }
  | { kind: "schedule"; record?: Schedule }
  | { kind: "flow"; record?: Flow }
  | { kind: "post"; record?: Post }
  | { kind: "handoff" }
  | { kind: "event"; record: EventRow }
  | { kind: "emergency" }
  | { kind: "response"; value: unknown };
export type Open = (panel: Panel) => void;
export type Page =
  | "Live team"
  | "Today"
  | "Objectives"
  | "Work"
  | "Inbox"
  | "Handoffs"
  | "Browser"
  | "Organization"
  | "Agents"
  | "Skills"
  | "Memory"
  | "Schedules"
  | "Workflows"
  | "Outbox"
  | "Activity"
  | "Settings";
