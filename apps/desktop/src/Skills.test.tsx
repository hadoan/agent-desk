import { emptySnapshot } from "./fixtures";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Snapshot } from "./api";
import { Editor } from "./Editor";
import type { Skill, Run, SkillManifest } from "./generated";
import { Locale, type Language } from "./i18n";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
beforeEach(() => {
  document.documentElement.lang = "en";
});
afterEach(cleanup);
const original: Skill = {
  id: "draft",
  name: "Draft",
  path: "",
  digest: "one",
  text: "Summarize",
  description: "Notes",
  reviewed: true,
};
const copy: Skill = { ...original, id: "other", name: "Other" };
const candidate: Skill = {
  ...original,
  digest: "two",
  text: "Summarize accurately",
  reviewed: false,
};
const run: Run = {
  id: "r1",
  status: "succeeded",
  task: "private-task",
  agent: "editor",
  runtime: "demo",
  input: "",
  text: "",
  destination: "",
  fingerprint: "",
  decision: "",
  receipt: "",
  created: 1,
  expires: 0,
  attempt: 1,
};
const check = {
  id: "draft",
  digest: "two",
  base: "one",
  run: "r1",
  input: "Example data",
  expected: "accurately",
  passed: true,
};
const state: Snapshot = {
  ...emptySnapshot(),
  skills: [copy, original, candidate],
  attempts: [
    {
      run: "r1",
      started: 1,
      ended: 2,
      number: 1,
      outcome: "succeeded",
      skill_digest: "one",
      runtime: "demo",
      cost: null,
      tokens: "18446744073709551615",
    },
  ],
  skillBindings: { r1: "draft" },
  runs: [run],
  agents: [],
  messages: [],
  notes: [],
  schedules: [],
  events: [],
  tasks: [],
  paused: false,
  used: 1,
  limit: 10,
};
function show(
  skill?: Skill,
  override: Partial<Snapshot> = {},
  lang: Language = "en",
) {
  const save = vi.fn();
  render(
    <Locale.Provider value={lang}>
      <Editor
        workspace="sandbox"
        open={vi.fn()}
        save={save}
        s={{ ...state, ...override }}
        panel={
          skill
            ? { kind: "skill", record: skill }
            : { kind: "run", record: run }
        }
      />
    </Locale.Provider>,
  );
  return save;
}
it("exports only the reviewed revision displayed in the editor", () => {
  const save = show(original);
  fireEvent.click(screen.getByRole("button", { name: /Export .* SKILL.md/ }));
  expect(save).toHaveBeenCalledWith("export-skill", {
    id: original.id,
    digest: original.digest,
  });
});
function enterExample() {
  for (const [label, value] of [
    [/Sanitized example/, check.input],
    [/Expected instruction/, check.expected],
  ] as const) {
    const field = screen.getByLabelText(label);
    expect(field.hasAttribute("required")).toBe(true);
    fireEvent.change(field, { target: { value } });
  }
}
it("proposes only against the exact run binding, without copying private task metadata", () => {
  const save = show();
  expect(screen.getByText(/Tokens · 18446744073709551615/)).toBeTruthy();
  fireEvent.click(screen.getByText("Propose skill revision · Draft"));
  const body = screen.getByLabelText(/SKILL.md/);
  expect((body as HTMLTextAreaElement).value).toBe(original.text);
  fireEvent.change(body, { target: { value: candidate.text } });
  enterExample();
  fireEvent.change(screen.getByLabelText(/Expected outcome/), {
    target: { value: "Answer accurately." },
  });
  fireEvent.click(
    screen.getByRole("button", { name: "Propose skill revision" }),
  );
  expect(save).toHaveBeenCalledWith("skill", {
    id: "draft",
    base: "one",
    run: "r1",
    text: candidate.text,
    input: check.input,
    expected: check.expected,
    outcome: "Answer accurately.",
  });
});
it("records an owner assessment before approval and binds the approval to its evidence", () => {
  const proposal = { ...check, outcome: "Answer accurately." };
  const save = show(candidate, { skillChecks: [proposal] });
  expect(screen.queryByRole("button", { name: /Approve/ })).toBeNull();
  fireEvent.change(screen.getByLabelText("Example answer"), {
    target: { value: "A summary." },
  });
  fireEvent.change(screen.getByLabelText("Assessment rationale"), {
    target: { value: "Preserves all findings." },
  });
  fireEvent.change(screen.getByRole("combobox", { name: /Does the answer/ }), {
    target: { value: "pass" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Record assessment" }));
  expect(save).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
  expect(save).toHaveBeenCalledWith("evaluate-skill", {
    id: "draft",
    digest: "two",
    run: "r1",
    base: "one",
    input: check.input,
    outcome: proposal.outcome,
    output: "A summary.",
    reason: "Preserves all findings.",
    verdict: "pass",
  });
  cleanup();
  for (const passed of [false, true]) {
    const evaluation = {
      output: "A summary.",
      reason: "Assessment notes.",
      passed,
      fingerprint: "confirmed",
    };
    const approve = show(candidate, {
      skillChecks: [{ ...proposal, evaluation }],
    });
    expect(screen.getByText(evaluation.reason)).toBeTruthy();
    expect(screen.queryByText("Record assessment")).toBeNull();
    if (passed) {
      fireEvent.click(screen.getByRole("button", { name: /Approve/ }));
      expect(approve).toHaveBeenCalledWith("review-skill", {
        id: "draft",
        digest: "two",
        evaluation: "confirmed",
      });
    } else {
      expect(screen.queryByRole("button", { name: /Approve/ })).toBeNull();
    }
    cleanup();
  }
});
it("requires a binding and an active digest even for unique legacy attempts", () => {
  for (const override of [
    { skills: [original], skillBindings: {} },
    { skills: [{ ...original, reviewed: false }] },
    { skillBindings: { r1: "missing" } },
  ]) {
    show(undefined, override);
    expect(screen.queryByText(/Propose skill revision/)).toBeNull();
    cleanup();
  }
});
it("attributes activity by binding and digest, with only unambiguous legacy fallback", () => {
  const cases: [Skill, Partial<Snapshot>, boolean][] = [
    [original, {}, true],
    [candidate, {}, false],
    [copy, {}, false],
    [original, { skillBindings: {} }, false],
    [original, { skillBindings: {}, skills: [original] }, true],
  ];
  for (const [skill, override, matched] of cases) {
    show(skill, override);
    expect(screen.getByText(/Successful attempts/).textContent).toContain(
      matched ? "1 / 1" : "0 / 0",
    );
    cleanup();
  }
});
const legacyManifest: SkillManifest = {
  schema: 1,
  name: "Draft",
  description: "Notes",
  digest: "one",
  license: null,
  compatibility: null,
  metadata: {},
  tools: null,
  files: [],
  mode: "adapted",
  trust: "built-in",
  origin: { preset: "draft", version: 1 },
};

function packageDetails() {
  const detail = screen.getByText("Package details").closest("details")!;
  return JSON.parse(detail.querySelector("pre")!.textContent!);
}

it("displays only the selected ID's origin when a local import matches a preset", () => {
  const imported = {
    git: "",
    revision: "",
    subdir: "",
    archive: "local-copy.adskill",
    folder: "",
  };
  const manifest: SkillManifest = {
    ...legacyManifest,
    trust: "unreviewed",
    origin: { ...imported, archive: "" },
    sources: {
      draft: { trust: "built-in", origin: legacyManifest.origin },
      other: { trust: "unreviewed", origin: imported },
    },
  };
  show(copy, { manifests: { one: manifest } });
  expect(packageDetails()).toEqual({
    ...legacyManifest,
    trust: "unreviewed",
    origin: imported,
  });
  expect(screen.getByText("local-copy.adskill")).toBeTruthy();
  cleanup();
  show(original, { manifests: { one: manifest } });
  expect(packageDetails()).toEqual(legacyManifest);
  expect(document.body.textContent).not.toContain("local-copy.adskill");
});

it("withholds ambiguous legacy trust and preserves an unambiguous original", () => {
  for (const manifest of [legacyManifest, { ...legacyManifest, sources: {} }]) {
    show(copy, { manifests: { one: manifest } });
    expect(screen.getByText("Unknown", { selector: "bdi" })).toBeTruthy();
    expect(packageDetails()).not.toHaveProperty("trust");
    expect(packageDetails()).not.toHaveProperty("origin");
    cleanup();
  }
  show(original, { skills: [original], manifests: { one: legacyManifest } });
  expect(packageDetails()).toEqual(legacyManifest);
});
it("sends a literal check for the displayed unreviewed digest", () => {
  const save = show(candidate);
  fireEvent.click(
    screen.getByText("Check skill text", { selector: "summary" }),
  );
  enterExample();
  fireEvent.click(screen.getByRole("button", { name: "Check skill text" }));
  expect(save).toHaveBeenCalledWith("skill-test", {
    id: "draft",
    digest: "two",
    input: check.input,
    expected: check.expected,
  });
});
it("blocks failed and outdated proposals and ignores checks for aliases", () => {
  for (const invalid of [
    { ...check, passed: false },
    { ...check, base: "older" },
  ]) {
    show(candidate, { skillChecks: [invalid] });
    expect(screen.getByRole("alert")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Approve/ })).toBeNull();
    cleanup();
  }
  const save = show(candidate, {
    skillChecks: [check, { ...check, id: "other", passed: false }],
  });
  expect(screen.getByText("Instruction found")).toBeTruthy();
  expect(screen.getByText(check.input)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: /Approve/ }));
  expect(save).toHaveBeenCalledWith("review-skill", {
    id: "draft",
    digest: "two",
  });
});
it("requires two clicks to restore a previously reviewed or active folder-backed revision", () => {
  for (const skill of [candidate, { ...original, path: "sample" }]) {
    const save = show(skill, {
      skills: [skill],
      reviewedSkills: { draft: ["two"] },
    });
    fireEvent.click(screen.getByRole("button", { name: "Restore snapshot" }));
    expect(save).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    expect(save).toHaveBeenCalledWith("restore-skill", {
      id: "draft",
      digest: skill.digest,
      confirm: "restore-snapshot",
    });
    cleanup();
  }
  show(candidate, { reviewedSkills: { other: ["two"] } });
  expect(screen.queryByRole("button", { name: "Restore snapshot" })).toBeNull();
});
it("shows the current offline pin despite stale panel data and allows folder reapproval", () => {
  const save = show(candidate, {
    skills: [{ ...candidate, reviewed: true, path: "sample" }],
    snapshotPins: { draft: "two" },
  });
  expect(screen.getByText("Offline snapshot")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Restore snapshot" })).toBeNull();
  fireEvent.click(
    screen.getByRole("button", { name: "Approve and track folder again" }),
  );
  expect(save).toHaveBeenCalledWith("review-skill", {
    id: "draft",
    digest: "two",
  });
});
it("localizes revision status and restore controls", () => {
  for (const [lang, status, button] of [
    ["de", "Früher genehmigt", "Gespeicherte Kopie wiederherstellen"],
    ["vi", "Đã được duyệt trước đây", "Khôi phục bản lưu"],
  ] as const) {
    show(candidate, { reviewedSkills: { draft: ["two"] } }, lang);
    expect(screen.getByText(status)).toBeTruthy();
    expect(screen.getByRole("button", { name: button })).toBeTruthy();
    cleanup();
  }
});
