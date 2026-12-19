import {
  faultMessages,
  type Fault,
  type FaultCode,
  type Agent,
  type Task,
  type Run,
  type Snapshot,
} from "./generated";

export function faultFixture(code: FaultCode): Fault {
  return {
    version: 1,
    code,
    message: faultMessages[code],
    correlation: "82a67d79-52e6-41f0-b64b-14f02ed0da32",
  };
}

// Build a fresh, complete IPC snapshot for every test. Required fields in the
// generated contract must be present even in tests of a single panel.
export function emptySnapshot(): Snapshot {
  return {
    agents: [],
    tasks: [],
    runs: [],
    notes: [],
    skills: [],
    events: [],
    messages: [],
    schedules: [],
    paused: false,
    used: 0,
    limit: 10,
    grants: {},
    review_dates: {},
    retention: {},
    note_versions: {},
    engineering: { tickets: [] },
    toolReceipts: {},
    localGrants: {},
    connections: {},
    transmissions: {},
    reviewedSkills: {},
    snapshotPins: {},
    skillChecks: [],
    skillBindings: {},
    manifests: {},
    policy: { version: 0, restrictions: [], capabilities: [], mode: "manual" },
    attempts: [],
    board: { workspace: "sample", flows: [], posts: [] },
    spend: { configured: false, paused: true, month: "2026-01" },
  };
}
export function agentFixture(id: string): Agent {
  return {
    id,
    name: id,
    role: "Editor",
    goal: "",
    manager: "owner",
    department: "",
    skill: "",
    runtime: "manual",
    status: "active",
    kind: "agent",
  };
}
export function taskFixture(id: string, title: string, owner: string): Task {
  return {
    id,
    title,
    owner,
    status: "claimed",
    priority: "",
    due: "",
    criteria: "",
    dependencies: "",
    collaborators: "",
    branch: "",
    link: "",
  };
}
export function manualRun(agent: string): Run {
  return {
    id: "r",
    runtime: "manual",
    agent,
    task: "T",
    input: "Approved input",
    text: "",
    destination: "",
    status: "manual",
    fingerprint: "",
    decision: "",
    receipt: "",
    created: 1,
    expires: 0,
    attempt: 1,
  };
}
