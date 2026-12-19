import { useState, type ReactNode } from "react";
import { Copy, Play, SquarePen, TriangleAlert } from "lucide-react";
import type { Agent, Task, Run, Skill, Schedule, Responses } from "./generated";
import type { Panel, Open } from "./navigation";
import {
  call,
  skillStatus,
  useRead,
  values,
  type Command,
  type Fields,
  type Snapshot,
  type Save,
} from "./api";
import { Alert, Badge, Field, Json } from "./ui";
import { useEventText, useStamp, useText } from "./i18n";
import { Workflow, Publication } from "./Planning";
import { TaskHandoff } from "./TaskHandoff";
import {
  AssessmentFields,
  ExpectedOutcome,
  OutcomeEvidence,
  useOutcomeText,
} from "./SkillOutcome";
import { ClaudeLauncher, Supervise } from "./Connections";
import {
  CodexCheck,
  CodexModel,
  useCodexCheck,
  validModel,
} from "./CodexProvider";
import { costFor, runtimeName, runtimeOf, runStatus } from "./usage";
import { MemoryEditor } from "./Memory";
import { PublisherCheck } from "./PublisherCheck";
import { DraftHistory } from "./DraftHistory";
type Props = {
  workspace: string;
  s: Snapshot;
  panel: Panel;
  open: Open;
  save: Save;
};

export function Submit({
  command,
  label = "Save",
  children,
  save,
  confirm,
  disabled = false,
}: {
  command: (pick: Fields) => Command;
  label?: string;
  children?: ReactNode;
  save: Save;
  confirm?: boolean;
  disabled?: boolean;
}) {
  const t = useText();
  const [check, ask] = useState(false);
  return (
    <form
      className="fields"
      onChange={() => ask(false)}
      onSubmit={(e) => {
        e.preventDefault();
        if (disabled) return;
        const request = command(values(e.currentTarget));
        if (
          (confirm ||
            (request[0] === "note" && request[1].status === "deleted")) &&
          !check
        ) {
          ask(true);
          return;
        }
        void save(...request);
      }}
    >
      {children}
      <div className="actions wide">
        {check && (
          <button type="button" onClick={() => ask(false)}>
            {t("Cancel")}
          </button>
        )}
        <button disabled={disabled} className={check ? "danger" : "primary"}>
          {t(check ? "Confirm" : label)}
        </button>
      </div>
    </form>
  );
}
function Id({ record }: { record?: { id: string } }) {
  return (
    <Field
      label="ID"
      name="id"
      required
      value={record?.id}
      locked={!!record?.id}
    />
  );
}
function SkillChoices({
  options,
  selected,
  change,
  label,
}: {
  options: string[];
  selected: string[];
  change: (ids: string[]) => void;
  label: string;
}) {
  const t = useText();
  return (
    <fieldset className="wide skill-choices">
      <legend>
        {t(label)} · {selected.length}
      </legend>
      <div>
        {options.map((id) => {
          const checked = selected.includes(id);
          return (
            <label key={id} className="check">
              <input
                type="checkbox"
                checked={checked}
                disabled={!checked && selected.length >= 32}
                onChange={() =>
                  change(
                    checked
                      ? selected.filter((x) => x !== id)
                      : [...selected, id],
                  )
                }
              />
              <bdi>{id}</bdi>
            </label>
          );
        })}
      </div>
    </fieldset>
  );
}
function AgentEditor({
  record: a,
  s,
  save,
  open,
  human,
  workspace,
}: { record?: Agent; human?: boolean } & Pick<
  Props,
  "s" | "save" | "open" | "workspace"
>) {
  const t = useText();
  // Claude Code is a connection on a Manual agent, not a stored runtime.
  const configuredClaude =
    !!a?.id &&
    a.runtime === "manual" &&
    s.connections?.[a.id]?.provider === "claude";
  const [runtime, selectRuntime] = useState(
    configuredClaude ? "claude" : a?.runtime || "manual",
  );
  const [model, setModel] = useState("");
  const [claude, setClaude] = useState({
    path: "",
    sha256: "",
    model: "opus",
    effort: "high",
    auth: "sign-in",
  });
  const [error, fail] = useState<unknown>();
  const probe = useCodexCheck(workspace);
  // The roster view intentionally omits connection metadata. Preserve the
  // existing binding on profile edits, but never copy it to a new agent.
  const configured = !!a?.id && a.runtime === "codex";
  const connect = !human && runtime === "codex" && !configured;
  const connectClaude = !human && runtime === "claude" && !configuredClaude;
  const claudeReady =
    !!claude.path.trim() &&
    /^[0-9a-f]{64}$/.test(claude.sha256) &&
    /^(opus|sonnet|haiku|claude-[a-z0-9-]{1,73})$/.test(claude.model);
  const submit: Save = async (...command) => {
    fail(undefined);
    const [action, args] = command;
    const id = action === "agent" ? args.id : undefined;
    if (!id || human) return save(...command);
    try {
      if (configuredClaude && runtime !== "claude")
        await call(workspace, "disconnect", { agent: id });
      if (!connectClaude) return await save(...command);
      await call(workspace, ...command);
    } catch (e) {
      fail(e);
      return;
    }
    await save("connect", {
      agent: id,
      provider: "claude",
      model: claude.model,
      effort: claude.effort,
      auth: claude.auth,
      path: claude.path.trim(),
      sha256: claude.sha256,
      confirm: "claude-code",
    });
  };
  const [picked, setPicked] = useState<string[]>();
  const last = s.runs.filter((r) => r.agent === a?.id).at(-1);
  if (a?.id === "owner") return <Json value={a} />;
  const skills = Array.from(
    new Set(s.skills.filter((sk) => sk.reviewed).map((sk) => sk.id)),
  );
  const assigned =
    picked ?? a?.skills ?? (a?.skill ? [a.skill] : skills.slice(0, 1));
  return (
    <>
      {a?.id && (
        <div className="actions">
          <button
            onClick={() =>
              open({
                kind: "agent",
                human,
                record: { ...a, id: "", name: a.name + " 2" },
              })
            }
          >
            <Copy />
            {t("Duplicate")}
          </button>
          {last && (
            <button onClick={() => open({ kind: "run", record: last })}>
              {t("Activity")} · {t(last.status)}
            </button>
          )}
        </div>
      )}
      <Alert error={error} />
      <Submit
        save={submit}
        disabled={
          (connect && (!probe.pin || !validModel(model))) ||
          (connectClaude && !claudeReady) ||
          (!human && skills.length > 0 && !assigned.length)
        }
        command={(pick) => [
          "agent",
          {
            ...pick(
              "id",
              "name",
              "role",
              "department",
              "manager",
              "status",
              "goal",
            ),
            ...(human
              ? { kind: "human", runtime: "manual" }
              : {
                  kind: "agent",
                  runtime: runtime === "claude" ? "manual" : runtime,
                  ...(assigned.length > 1
                    ? { skills: JSON.stringify(assigned) }
                    : { skill: assigned[0] ?? "" }),
                  ...(connect && {
                    codex_model: model || "default",
                    codex_sha256: probe.pin,
                  }),
                }),
          },
        ]}
      >
        <Id record={a} />
        <Field name="name" label="Name" value={a?.name} required />
        <Field name="role" label="Role" value={a?.role} required />
        <Field name="department" label="Department" value={a?.department} />
        <Field
          name="manager"
          label="Manager"
          value={a?.manager ?? "owner"}
          options={Array.from(
            new Set(["owner", ...s.agents.map((x) => x.id)]),
          ).filter((x) => x !== a?.id)}
        />
        <Field
          name="status"
          label="Status"
          value={a?.status ?? "active"}
          options={["active", "paused", "archived"]}
          required
        />
        {!human && (
          <>
            <label>
              {t("Runtime")} *
              <select
                name="runtime"
                required
                value={runtime}
                onChange={(e) => selectRuntime(e.target.value)}
              >
                {[
                  "manual",
                  "codex",
                  "claude",
                  // Keep a legacy demo value visible so editing never changes it silently.
                  ...(a?.runtime?.startsWith("demo") ? [a.runtime] : []),
                ].map((value) => (
                  <option value={value} key={value}>
                    {t(runtimeName(value))}
                  </option>
                ))}
              </select>
            </label>
            {runtime === "codex" && (
              <div className="wide">
                <p>
                  {t(
                    "Each send needs your approval and uses your ChatGPT plan limits. Scheduled runs are unavailable.",
                  )}
                </p>
                {configured ? (
                  <small>
                    {t(
                      "Saving keeps your Codex connection. Change the model or reconnect in Settings → AI Providers.",
                    )}
                  </small>
                ) : (
                  <>
                    <CodexCheck probe={probe} />
                    <CodexModel model={model} change={setModel} />
                    {!probe.pin && (
                      <small>
                        {t("Check your ChatGPT sign-in to enable connection.")}
                      </small>
                    )}
                  </>
                )}
              </div>
            )}
            {runtime === "claude" && (
              <div className="wide">
                {!configuredClaude && (
                  <p>
                    {t(
                      claude.auth === "sign-in"
                        ? "Claude Code uses your Claude account sign-in and plan limits. Each send requires approval."
                        : "Claude Code uses Anthropic API billing. Each send requires approval.",
                    )}
                  </p>
                )}
                {configuredClaude && a?.status === "active" && (
                  <ClaudeLauncher workspace={workspace} agent={a.id} />
                )}
                {configuredClaude ? (
                  <small>
                    {t(
                      "Saving keeps your Claude Code connection. Change the model or reconnect in Settings → AI Providers.",
                    )}
                  </small>
                ) : (
                  <>
                    <label>
                      {t("Sign-in method")}
                      <select
                        value={claude.auth}
                        onChange={(e) =>
                          setClaude({ ...claude, auth: e.target.value })
                        }
                      >
                        <option value="sign-in">{t("Claude account")}</option>
                        <option value="api-key">{t("Anthropic API key")}</option>
                      </select>
                    </label>
                    {claude.auth === "sign-in" ? (
                      <p>{t("Connecting switches the agent to supervised Claude Code. Sign in once with Open Claude Code before the first send.")}</p>
                    ) : (
                      <>
                        <p>
                          {t(
                            "In Windows Credential Manager, add a generic credential with this address and your Anthropic API key as the password.",
                          )}
                        </p>
                        <code>{`AgentDesk/anthropic/${workspace}`}</code>
                      </>
                    )}
                    <label>
                      {t("Claude Code executable path")} *
                      <input
                        value={claude.path}
                        onChange={(e) =>
                          setClaude({ ...claude, path: e.target.value })
                        }
                      />
                    </label>
                    <label>
                      {t("Executable SHA-256")} *
                      <input
                        value={claude.sha256}
                        onChange={(e) =>
                          setClaude({
                            ...claude,
                            sha256: e.target.value.trim().toLowerCase(),
                          })
                        }
                      />
                    </label>
                    <label>
                      {t("Model")} *
                      <input
                        value={claude.model}
                        onChange={(e) =>
                          setClaude({ ...claude, model: e.target.value.trim() })
                        }
                      />
                    </label>
                    <label>
                      {t("Effort")}
                      <select
                        value={claude.effort}
                        onChange={(e) =>
                          setClaude({ ...claude, effort: e.target.value })
                        }
                      >
                        {["low", "medium", "high", "max"].map((level) => (
                          <option key={level}>{level}</option>
                        ))}
                      </select>
                    </label>
                  </>
                )}
              </div>
            )}
            {(configured && runtime !== "codex") ||
            (configuredClaude && runtime !== "claude") ? (
              <p className="warn wide">
                {t(
                  "Cancel active work and disable this agent's schedules before switching runtimes.",
                )}
              </p>
            ) : null}
            <SkillChoices
              options={skills}
              selected={assigned}
              change={setPicked}
              label="Assigned skills"
            />
            <small className="wide">
              {t(
                skills.length
                  ? "The agent chooses which reviewed skills to use for each task. Preview shows the instructions shared with it."
                  : "Review a skill in Skills before running this agent.",
              )}
            </small>
          </>
        )}
        <Field name="goal" label="Goal" value={a?.goal} kind="area" />
      </Submit>
      {a?.id && human && (
        <details>
          <summary>
            {t("Access")} · {t(s.grants?.[a.id] || "—")}
          </summary>
          <p>{t("Only authenticated team members can use these grants.")}</p>
          <Submit
            command={(pick) => ["grant", { id: a.id, ...pick("role") }]}
            save={save}
            label="Grant"
            confirm
          >
            <Field
              name="role"
              label="Access"
              options={["worker", "reviewer", "release", "marketing"]}
              required
            />
          </Submit>
          {s.grants?.[a.id] && (
            <Submit
              command={() => ["revoke", { id: a.id }]}
              save={save}
              label="Revoke"
              confirm
            />
          )}
        </details>
      )}
      {a?.id &&
        s.tasks
          .filter((v) => v.owner === a.id)
          .map((v) => (
            <button
              className="row"
              key={v.id}
              onClick={() => open({ kind: "work", record: v })}
            >
              {v.id} · {v.title}
            </button>
          ))}
    </>
  );
}
function TaskEditor({
  record: a,
  s,
  save,
}: { record?: Task } & Pick<Props, "s" | "save">) {
  return (
    <Submit
      command={(pick) => [
        "task",
        pick(
          "id",
          "title",
          "owner",
          "priority",
          "due",
          "collaborators",
          "dependencies",
          "branch",
          "link",
          "criteria",
        ),
      ]}
      save={save}
    >
      <Id record={a} />
      <Field label="Title" name="title" value={a?.title} required />
      <Field
        label="Owner"
        name="owner"
        value={a?.owner}
        options={s.agents.map((x) => x.id)}
      />
      <Field
        label="Priority"
        name="priority"
        value={a?.priority || "normal"}
        options={["low", "normal", "high", "High", "urgent"]}
      />
      <Field label="Due" name="due" kind="date" value={a?.due} />
      <Field
        label="Collaborators"
        name="collaborators"
        value={a?.collaborators}
      />
      <Field
        label="Dependencies"
        name="dependencies"
        value={a?.dependencies}
        placeholder="TASK-1,TASK-2"
      />
      <Field label="Branch" name="branch" value={a?.branch} />
      <Field label="PR" name="link" value={a?.link} />
      <Field
        label="Acceptance criteria"
        name="criteria"
        kind="area"
        value={a?.criteria}
      />
    </Submit>
  );
}
function Work({
  record: a,
  workspace,
  s,
  open,
  save,
}: { record: Task } & Pick<Props, "workspace" | "s" | "open" | "save">) {
  const stamp = useStamp();
  const t = useText();
  const [choice, pick] = useState("");
  const agent =
    a.owner ||
    s.agents.find((x) => x.id === choice)?.id ||
    s.agents.find((x) => x.kind === "agent")?.id ||
    "";
  const person = s.agents.find((x) => x.id === agent);
  const selectionRun = s.runs.find((r) => r.task === a.id && r.picking);
  const scope = JSON.stringify([agent, person?.skills]);
  const [limit, setLimit] = useState<{ scope: string; ids: string[] }>();
  const subset = limit?.scope === scope ? limit.ids : [];
  const selection = JSON.stringify([scope, subset]);
  const [inspected, show] = useState<{
    token?: string;
    selection: string;
    result: Responses["preview"];
  }>();
  const preview =
    inspected?.token === s.window?.token && inspected?.selection === selection
      ? inspected.result
      : undefined;
  const [error, fail] = useState<unknown>();
  const [key] = useState(() => crypto.randomUUID());
  const args = { agent, task: a.id };
  const methods = subset.length ? { skills: JSON.stringify(subset) } : {};
  const [checking, setChecking] = useState(false);
  // Mirrors the engine: a relaxed mode sends to any connected provider
  // except a WebAssembly module, which needs bytes chosen by the owner.
  const provider = s.connections?.[agent]?.provider;
  const sendsOnStart =
    (s.policy?.mode ?? "manual") !== "manual" &&
    !!provider &&
    provider !== "wasm-v1" &&
    !a.id.startsWith("obj-");
  async function inspect() {
    if (checking) return;
    setChecking(true);
    show(undefined);
    fail(undefined);
    try {
      show({
        token: s.window?.token,
        selection,
        result: await call(workspace, "preview", {
          ...args,
          ...methods,
          runtime: person?.runtime ?? "",
          key,
        }),
      });
    } catch (e) {
      fail(e);
    } finally {
      setChecking(false);
    }
  }
  return (
    <>
      <div className="actions">
        <Badge>{a.status}</Badge>
        <strong>
          {a.id} · {a.title}
        </strong>
        <button onClick={() => open({ kind: "task", record: a })}>
          <SquarePen />
          {t("Edit")}
        </button>
      </div>
      <small>
        {[
          a.owner,
          t(a.priority.toLowerCase()),
          a.due,
          a.dependencies,
          a.branch,
          a.link,
          a.collaborators,
        ]
          .filter(Boolean)
          .join(" · ")}
      </small>
      <p>{a.criteria}</p>
      {a.status !== "done" && !selectionRun && (
        <>
          <div className="actions">
            <select
              aria-label={t("Agent")}
              value={agent}
              disabled={!!a.owner}
              onChange={(e) => pick(e.target.value)}
            >
              {s.agents.map((x) => (
                <option key={x.id} value={x.id}>
                  {x.name}
                </option>
              ))}
            </select>
            {a.status === "open" && (
              <button
                className="primary"
                disabled={!agent}
                onClick={() => save("claim", args)}
              >
                {t("Claim")}
              </button>
            )}
            {a.status === "claimed" && (
              <>
                <button onClick={() => save("release", args)}>
                  {t("Release")}
                </button>
                <button onClick={() => save("complete", args)}>
                  {t("Complete")}
                </button>
                {person?.kind === "agent" && (
                  <button
                    className="primary"
                    onClick={inspect}
                    aria-disabled={checking}
                    aria-busy={checking}
                  >
                    {t("Preview")} · {t(runtimeName(person.runtime))}
                  </button>
                )}
                {person?.kind === "agent" && s.policy?.mode === "auto" && (
                  <button
                    disabled={s.paused}
                    onClick={() =>
                      save("start", {
                        ...args,
                        ...methods,
                        runtime: person.runtime,
                        key,
                      })
                    }
                  >
                    <Play />
                    {t("Run now")} · {t("Auto")}
                  </button>
                )}
              </>
            )}
          </div>
          {a.status === "claimed" && person?.skills && (
            <details>
              <summary>
                {t("Available skills")} ·{" "}
                {subset.length ? subset.join(", ") : t("Agent chooses")}
              </summary>
              <small>
                {t(
                  "Leave all unchecked to offer every assigned skill. Select a subset to limit this run.",
                )}
              </small>
              <SkillChoices
                label="Limit this run"
                options={person.skills}
                selected={subset}
                change={(ids) => {
                  setLimit({ scope, ids });
                  show(undefined);
                }}
              />
            </details>
          )}
          <Alert error={error} focus />
          {preview && (
            <div className="block">
              <Badge>{runtimeName(preview.runtime)}</Badge>
              <p>
                {t(
                  sendsOnStart
                    ? "Approval mode sends this request to the connected provider when you choose Run now. Plan limits or charges may apply."
                    : preview.runtime === "codex"
                      ? "Run now prepares a request. Open it in Activity to review and send once with Codex. ChatGPT plan limits apply."
                      : preview.runtime === "manual"
                        ? "This handoff is manual. Check the destination before sharing."
                        : "Demo only",
                )}
              </p>
              <small>
                {t("Skills")} ·{" "}
                {subset.length
                  ? subset.join(", ")
                  : (person?.skills?.join(", ") ?? person?.skill)}{" "}
                &nbsp; / &nbsp; {t("Tool access")} · {t("No tools")}
              </small>
              <Json value={preview.input} />
              <button
                className="primary"
                disabled={s.paused}
                onClick={() =>
                  save("start", {
                    ...args,
                    ...methods,
                    runtime: preview.runtime,
                    plan: preview.plan,
                    key,
                  })
                }
              >
                <Play />
                {t("Run now")}
              </button>
            </div>
          )}
        </>
      )}
      {!selectionRun && <TaskHandoff key={a.id} s={s} task={a} save={save} />}
      {s.runs
        .filter((r) => r.task === a.id)
        .reverse()
        .map((r) => (
          <button
            className="row"
            key={r.id}
            onClick={() => open({ kind: "run", record: r })}
          >
            {r.picking && t("Open decision") + " · "}
            {stamp(r.created)} · {t(runtimeName(r.runtime))}{" "}
            <Badge>{runStatus(r)}</Badge>
          </button>
        ))}
    </>
  );
}
function NewHandoff({ run, save }: { run?: Run; save: Save }) {
  return (
    <Submit
      save={save}
      label="Add to handoffs"
      command={(pick) => [
        "handoffs-create",
        {
          ...(run && { run: run.id, fingerprint: run.fingerprint }),
          ...pick("title", "text", "destination", "reference", "reason"),
        },
      ]}
    >
      <Field name="title" label="Title" value={run?.task} required />
      <Field name="destination" label="Destination" value={run?.destination} />
      <Field
        name="text"
        label="Draft text"
        kind="area"
        value={run?.text}
        required
      />
      <Field name="reference" label="Reference" />
      <Field name="reason" label="Review note" />
    </Submit>
  );
}
function Result({
  record: r,
  save,
  s,
  workspace,
}: {
  record: Run;
  save: Save;
  s: Snapshot;
  workspace: string;
}) {
  const stamp = useStamp();
  const t = useText();
  const { id, fingerprint } = r;
  const [preparing, prepare] = useState(false);
  const [reported, setReported] = useState<string[]>([]);
  const provider = runtimeOf(s, r);
  // Only explain known worker failures. A draft can contain the very same
  // words and must always be displayed verbatim for human review.
  const failure =
    (r.status === "failed" || r.status === "retry_wait") &&
    [
      "provider_failed",
      "timeout",
      "incomplete_stream",
      "invalid_response",
      "tool_forbidden",
      "runtime_unavailable",
      "invalid_draft",
      "Plan invalidated or retry limit reached",
    ].includes(r.text)
      ? t(r.text)
      : r.text;
  const cost = s.attempts?.find(
    (a) => a.run === id && a.number === r.attempt,
  )?.cost;
  return (
    <>
      <div className="actions">
        <strong>
          {r.task} · {r.agent}
        </strong>
        <Badge>{runtimeName(provider)}</Badge>
        <Badge>{runStatus(r)}</Badge>
        <Badge>{r.decision}</Badge>
      </div>
      <small>
        {id} · {stamp(r.created)} · #{r.attempt}
      </small>
      {r.picking && (
        <div className="block">
          <strong>
            {t("Autonomous task selection")} · {r.picking}
          </strong>
          <p>
            {t(
              "The worker rechecks this decision before automatically claiming a task. A null task means wait. This response cannot authorize delivery.",
            )}
          </p>
          {r.status === "manual" && (
            <small>
              {t(
                "Return JSON with task (an offered ID or null), reason and optional skills or messages. Check Preview for eligible tasks and teammates.",
              )}
            </small>
          )}
        </div>
      )}
      {r.skill_pins && (
        <div className="block">
          <details>
            <summary>
              {t("Available skills")} · {Object.keys(r.skill_pins).join(", ")}
            </summary>
            {Object.entries(r.skill_pins).map(([skill, digest]) => (
              <p key={skill}>
                <bdi>{skill}</bdi> · <small>{digest}</small>
              </p>
            ))}
          </details>
          {r.status === "succeeded" && (
            <p>
              {t("Reported skills")} ·{" "}
              {r.used_skills?.join(", ") ||
                t(r.used_skills ? "None" : "Not reported")}
            </p>
          )}
        </div>
      )}
      <details open={r.status === "manual" && r.runtime !== "codex"}>
        <summary>{t("Preview")}</summary>
        <Json value={r.input} />
      </details>
      {["queued", "running", "manual", "supervising", "retry_wait"].includes(
        r.status,
      ) && (
        <button className="danger" onClick={() => save("cancel", { id })}>
          {t("Cancel")}
        </button>
      )}
      {r.status === "manual" &&
        r.runtime === "manual" &&
        s.connections?.[r.agent]?.provider === "claude" && (
          <div className="block">
            <ClaudeLauncher workspace={workspace} agent={r.agent} />
            <p>{t("Paste the reviewed input into Claude Code and submit the draft below.")}</p>
          </div>
        )}
      {r.status === "manual" && r.runtime !== "codex" && (
        <Submit
          command={(pick) => [
            "result",
            {
              id,
              ...pick("text"),
              ...(reported.length ? { skills: JSON.stringify(reported) } : {}),
            },
          ]}
          save={save}
          label="Submit result"
        >
          <Field name="text" label="Result" kind="area" required />
          {r.skill_pins && (
            <SkillChoices
              options={Object.keys(r.skill_pins)}
              selected={reported}
              change={setReported}
              label="Reported skills"
            />
          )}
        </Submit>
      )}
      {r.status === "manual" && r.runtime === "manual" && (
        <details>
          <summary>{t("Import Claude Code JSON")}</summary>
          <p>
            {t(
              "Run Claude Code in your terminal with -p --output-format json. Paste one successful result below. Only draft text goes to review.",
            )}
          </p>
          <Submit
            command={(pick) => [
              "result",
              { id, format: "claude-json", ...pick("text") },
            ]}
            save={save}
            label="Import draft"
          >
            <Field name="text" label="Claude Code JSON" kind="area" required />
          </Submit>
        </details>
      )}
      {r.text && (
        <>
          <h3>{t("Result")}</h3>
          {failure !== r.text && <p>{failure}</p>}
          <Json value={r.text} />
          {r.status === "succeeded" && (
            <details
              onToggle={(event) => {
                if (event.currentTarget.open) prepare(true);
              }}
            >
              <summary>{t("Add to handoffs")}</summary>
              {preparing && <NewHandoff run={r} save={save} />}
            </details>
          )}
        </>
      )}
      {r.decision && (
        <>
          <p>
            {t("Destination")} · {r.destination}
          </p>
          <p>
            {t("Manual delivery only")} · {costFor(t, provider, cost)}
          </p>
          <small>
            {t(r.expires * 1000 > Date.now() ? "Expires" : "Expired")} ·{" "}
            {stamp(r.expires)} · {fingerprint}
          </small>
        </>
      )}
      {r.decision && fingerprint && (
        <DraftHistory
          key={JSON.stringify([workspace, id, fingerprint, r.decision])}
          workspace={workspace}
          run={r}
        />
      )}
      {r.decision === "pending" && r.expires * 1000 > Date.now() && (
        <div className="actions">
          {[
            ["approved", "Approve"],
            ["rejected", "Reject"],
            ["changes", "Request changes"],
          ].map(([decision, label]) => (
            <button
              key={decision}
              className={decision === "approved" ? "primary" : ""}
              onClick={() => save("decide", { id, fingerprint, decision })}
            >
              {t(label)}
            </button>
          ))}
        </div>
      )}
      {r.decision && r.decision !== "delivered" && (
        <details>
          <summary>{t("Edit")}</summary>
          <p>{t("Saving edits requires a new review.")}</p>
          <Submit
            command={(pick) => [
              "edit",
              { id, fingerprint, ...pick("text", "destination") },
            ]}
            save={save}
          >
            <Field
              name="text"
              label="Result"
              value={r.text}
              kind="area"
              required
            />
            <Field
              name="destination"
              label="Destination"
              value={r.destination}
              required
            />
          </Submit>
        </details>
      )}
      {r.decision === "approved" && r.expires * 1000 > Date.now() && (
        <Submit
          command={(pick) => ["receipt", { id, fingerprint, ...pick("text") }]}
          save={save}
          label="Record receipt"
        >
          <Field name="text" label="Receipt" required />
        </Submit>
      )}
      {r.receipt && <Json value={r.receipt} />}
    </>
  );
}
function CheckFields() {
  const t = useText();
  return (
    <>
      <p className="wide">
        {t(
          "Only the SKILL.md body is searched for the exact instruction. The example is context only. No model runs.",
        )}
      </p>
      <Field
        name="input"
        label="Sanitized example"
        kind="area"
        required
        hint="Remove private data and secrets. Maximum 2,048 bytes."
      />
      <Field
        name="expected"
        label="Expected instruction"
        required
        hint="Exact text, up to 512 bytes."
      />
    </>
  );
}

function SkillReview({ s, a, save }: { a: Skill } & Pick<Props, "s" | "save">) {
  const t = useText();
  const outcomeText = useOutcomeText();
  const status = skillStatus(s, a);
  const pinned = status === "Offline snapshot";
  const previous = status === "Previously approved";
  const active = s.skills.find((x) => x.id === a.id && x.reviewed);
  const checks =
    s.skillChecks?.filter((x) => x.id === a.id && x.digest === a.digest) ?? [];
  const incompatible = s.manifests?.[a.digest]?.mode === "incompatible";
  const stale =
    !previous && !a.reviewed && checks.some((x) => x.base !== active?.digest);
  const blocked =
    incompatible ||
    stale ||
    checks.some((x) => !x.passed || (x.outcome && !x.evaluation?.passed));
  const evaluation = checks.find((x) => x.outcome)?.evaluation?.fingerprint;
  const restore = previous || (a.reviewed && !!a.path && !pinned);
  const approve = !a.reviewed || (pinned && !!a.path);
  const revision = { id: a.id, digest: a.digest };
  return (
    <>
      {checks.map((check, index) => (
        <section
          key={JSON.stringify([
            index,
            check.id,
            check.digest,
            check.run,
            check.base,
            check.input,
            check.outcome,
          ])}
        >
          <h3>
            {t(check.passed ? "Instruction found" : "Instruction missing")}
          </h3>
          <small>
            {t("Run")} · {check.run} · {t("Based on")} · {check.base}
          </small>
          <p>{t("Sanitized example")}</p>
          <Json value={check.input} />
          <p>{t("Expected instruction")}</p>
          <Json value={check.expected} />
          {check.outcome && <OutcomeEvidence check={check} />}
          {check.outcome &&
            check.passed &&
            !check.evaluation &&
            !stale &&
            !incompatible &&
            !a.reviewed && (
              <Submit
                command={(pick) => [
                  "evaluate-skill",
                  {
                    ...revision,
                    base: check.base,
                    run: check.run,
                    input: check.input,
                    outcome: check.outcome!,
                    ...pick("output", "reason", "verdict"),
                  },
                ]}
                save={save}
                label={outcomeText("Record assessment")}
                confirm
              >
                <AssessmentFields />
              </Submit>
            )}
          {!check.passed && (
            <p role="alert">
              {t(
                "Edit the skill body and propose a new revision before approval.",
              )}
            </p>
          )}
        </section>
      ))}
      <details>
        <summary>{t("Check skill text")}</summary>
        <Submit
          command={(pick) => [
            "skill-test",
            { ...revision, ...pick("input", "expected") },
          ]}
          save={save}
          label="Check skill text"
        >
          <CheckFields />
        </Submit>
      </details>
      {incompatible && <p role="alert">{t("Unsupported tool requirement")}</p>}
      {stale && (
        <p role="alert">
          {t(
            "The active version changed. Propose a revision from a run using the current version.",
          )}
        </p>
      )}
      {pinned && a.path && (
        <p>
          {t(
            "This skill uses a saved copy. Folder changes are ignored until you approve the folder again.",
          )}
        </p>
      )}
      {!blocked && (approve || restore) && active && (
        <p className="warn">
          {t(
            "Changing the active skill cancels its live runs and sends undelivered drafts back for review.",
          )}
        </p>
      )}
      {!blocked && approve && (
        <button
          className="primary"
          onClick={() =>
            save(
              "review-skill",
              evaluation ? { ...revision, evaluation } : revision,
            )
          }
        >
          {pinned
            ? t("Approve and track folder again")
            : t("Review") + " · " + t("Approve")}
        </button>
      )}
      {!blocked && restore && (
        <Submit
          command={() => [
            "restore-skill",
            { ...revision, confirm: "restore-snapshot" },
          ]}
          save={save}
          label="Restore snapshot"
          confirm
          key={JSON.stringify([
            a.id,
            a.digest,
            active?.digest,
            s.snapshotPins?.[a.id],
          ])}
        >
          <p className="wide">
            {t(
              a.path
                ? "Restore the exact saved copy for all assigned agents. This leaves the folder untouched and ignores later folder changes until you approve it again."
                : "Restore the exact saved copy for all assigned agents.",
            )}
          </p>
        </Submit>
      )}
    </>
  );
}

function revisionManifest(skill: Skill, s: Snapshot, unique: boolean) {
  const manifest = s.manifests?.[skill.digest];
  if (!manifest || manifest.digest !== skill.digest) return;
  const { sources, origin, trust, ...content } = manifest;
  // Legacy projections only identify a source if the digest has a
  // single owner. Never include a sibling's path in the details panel.
  const binding = sources
    ? Object.hasOwn(sources, skill.id)
      ? sources[skill.id]
      : undefined
    : unique
      ? { origin, trust }
      : undefined;
  const source = binding?.origin;
  const matches =
    source &&
    ("preset" in source
      ? source.preset === skill.id && binding.trust === "built-in"
      : source.folder === skill.path && binding.trust === "unreviewed");
  return {
    details: matches ? { ...content, ...binding } : content,
    origin: matches ? source : undefined,
  };
}

function SkillEditor({
  record,
  s,
  save,
  workspace,
}: { record?: Skill } & Pick<Props, "s" | "save" | "workspace">) {
  const stamp = useStamp();
  const t = useText();
  const [source, choose] = useState(
    record?.path ? "Import folder" : "SKILL.md",
  );
  const a =
    record &&
    s.skills.find((x) => x.id === record.id && x.digest === record.digest);
  if (record && !a)
    return <Alert error="This revision is no longer available." />;
  const other = s.skills.filter(
    (x) => x.id === a?.id && x.digest !== a?.digest,
  );
  const unique =
    !!a && !s.skills.some((x) => x.digest === a.digest && x.id !== a.id);
  const manifest = a && revisionManifest(a, s, unique);
  const origin = manifest?.origin;
  const label = origin
    ? "preset" in origin
      ? "Agent Desk"
      : origin.folder || origin.archive || origin.git || "SKILL.md"
    : !manifest && unique
      ? a?.path || "Agent Desk"
      : t("Unknown");
  const attempts =
    s.attempts?.filter((x) => {
      if (!a) return false;
      const pins = s.runs.find((r) => r.id === x.run)?.skill_pins;
      if (pins) return pins[a.id] === a.digest;
      if (x.skill_digest !== a.digest) return false;
      const id = s.skillBindings?.[x.run];
      return id === undefined ? unique : id === a.id;
    }) ?? [];
  return (
    <>
      {a && (
        <>
          <Badge>{skillStatus(s, a)}</Badge>
          <small>{a.digest}</small>
          {manifest && (
            <details>
              <summary>{t("Package details")}</summary>
              <Json value={manifest.details} />
            </details>
          )}
          <p>
            {t("Source")} · <bdi>{label}</bdi> · {t("Text only")}
          </p>
          <p>
            {t("Successful attempts")} ·{" "}
            {attempts.filter((x) => x.outcome === "succeeded").length} /{" "}
            {attempts.length}
          </p>
          <Json value={a.text} />
          {attempts.length > 0 && (
            <details>
              <summary>{t("Activity")}</summary>
              {attempts.map((x) => (
                <p key={x.run + x.number}>
                  {stamp(x.started)} · {x.run} · #{x.number} · {t(x.outcome)} ·{" "}
                  {costFor(t, x.runtime, x.cost)}
                </p>
              ))}
            </details>
          )}
          {a.reviewed && (
            <>
              <button
                onClick={() =>
                  save("export-skill", { id: a.id, digest: a.digest })
                }
              >
                {t("Export")} · SKILL.md
              </button>
              <details>
                <summary>{t("Export")} · .adskill</summary>
                <p>{t("Unencrypted. Includes scripts and assets.")}</p>
                <Submit
                  save={save}
                  command={(pick) => [
                    "archive-skill",
                    { id: a.id, digest: a.digest, ...pick("parent") },
                  ]}
                  label="Export"
                  confirm
                >
                  <Field name="parent" label="Destination folder" required />
                </Submit>
              </details>
            </>
          )}
          <SkillReview {...{ s, a, save }} />
        </>
      )}
      {other.map((o) => (
        <details key={o.digest}>
          <summary>
            {t("History")} · {o.digest.slice(0, 12)}
          </summary>
          <Json value={lineChanges(o.text, a?.text ?? "")} />
        </details>
      ))}
      <PublisherCheck
        key={JSON.stringify([workspace, a?.id, a?.digest])}
        {...{ workspace, save }}
      />
      <details>
        <summary>{t("Discover skills")}</summary>
        <Submit
          save={save}
          command={(pick) => ["discover", pick("path")]}
          label="Preview"
        >
          <Field name="path" label="Skills directory" required />
        </Submit>
      </details>
      <label>
        {t("Source")}
        <select value={source} onChange={(e) => choose(e.target.value)}>
          {["SKILL.md", "Import folder", "Git", ".adskill"].map((x) => (
            <option key={x} value={x}>
              {t(x)}
            </option>
          ))}
        </select>
      </label>
      <Submit
        command={(pick) => [
          "skill",
          source === "Git"
            ? pick("id", "repo", "revision", "subdir")
            : source === ".adskill"
              ? pick("id", "archive")
              : source === "Import folder"
                ? pick("id", "path")
                : pick("id", "text"),
        ]}
        save={save}
      >
        <Id record={a} />
        {source === "Git" ? (
          <>
            <Field name="repo" label="Repository folder" required />
            <Field name="revision" label="Commit ID" required />
            <Field name="subdir" label="Skill path in repository" required />
          </>
        ) : source === ".adskill" ? (
          <Field name="archive" label=".adskill" required />
        ) : source === "Import folder" ? (
          <Field name="path" label="Import folder" value={a?.path} required />
        ) : (
          <Field
            name="text"
            label="SKILL.md"
            kind="area"
            value={
              a?.text ??
              "---\nname: draft-summary\ndescription: Summarize the supplied task for review.\n---\nWrite one concise paragraph."
            }
            required
          />
        )}
      </Submit>
    </>
  );
}
function ScheduleEditor({
  workspace,
  record: a,
  s,
  save,
  open,
}: { record?: Schedule } & Pick<Props, "workspace" | "s" | "save" | "open">) {
  const t = useText();
  return (
    <>
      {a?.id && (
        <>
          <div className="actions">
            <button
              onClick={() =>
                open({
                  kind: "schedule",
                  record: { ...a, id: "", enabled: false },
                })
              }
            >
              <Copy />
              {t("Duplicate")}
            </button>
            <Submit
              command={() => ["unschedule", { id: a.id }]}
              save={save}
              label="Remove"
              confirm
            />
          </div>
          <Starts workspace={workspace} id={a.id} />
        </>
      )}
      <Submit
        command={(pick) => [
          "schedule",
          pick("id", "agent", "task", "time", "zone", "rule", "enabled"),
        ]}
        save={save}
      >
        <Id record={a} />
        <Field
          name="agent"
          label="Agent"
          value={a?.agent}
          options={s.agents.filter((x) => x.kind === "agent").map((x) => x.id)}
          required
        />
        <Field
          name="task"
          label="Task"
          value={a?.task}
          options={s.tasks.map((x) => x.id)}
        />
        <Field
          name="time"
          label="Time"
          kind="time"
          value={a?.time || "09:00"}
          required
        />
        <Field
          name="zone"
          label="Time zone"
          value={a?.zone || "Europe/Berlin"}
          required
        />
        <Field
          name="rule"
          label="Rule"
          value={a?.rule || "daily"}
          hint="manual · daily · weekdays · weekly:Mon · custom:Mon,Tue · interval:60:1743500000"
          required
        />
        <Field
          name="enabled"
          label="Enabled"
          value={a?.enabled ?? false}
          options={a?.id ? ["false", "true"] : ["false"]}
          required
        />
      </Submit>
    </>
  );
}
function Starts({ workspace, id }: { workspace: string; id: string }) {
  const { data, error } = useRead(workspace, ["next", { id }]);
  const t = useText();
  return (
    <div>
      <h3>{t("Next starts")}</h3>
      <Alert error={error} />
      {data?.map((slot) => (
        <p key={slot.utc}>
          {slot.local} · {new Date(slot.utc * 1000).toISOString()}
        </p>
      ))}
    </div>
  );
}
export function Editor({ panel: p, s, workspace, open, save }: Props) {
  const t = useText();
  const eventText = useEventText();
  const stamp = useStamp();
  switch (p.kind) {
    case "agent":
      return (
        <AgentEditor
          key={JSON.stringify([workspace, p.record?.id])}
          record={p.record}
          human={p.human}
          {...{ s, save, open, workspace }}
        />
      );
    case "task":
      return <TaskEditor record={p.record} {...{ s, save }} />;
    case "work":
      return (
        <Work
          key={JSON.stringify([workspace, p.record.id])}
          record={p.record}
          {...{ workspace, s, open, save }}
        />
      );
    case "run": {
      const current = s.runs.find((x) => x.id === p.record.id);
      const attempts = s.attempts?.filter((x) => x.run === p.record.id) ?? [];
      const id = s.skillBindings?.[p.record.id];
      const revisions = current?.skill_pins
        ? s.skills.filter(
            (x) => x.reviewed && current.skill_pins?.[x.id] === x.digest,
          )
        : id && attempts.length
          ? s.skills.filter(
              (x) =>
                x.id === id &&
                x.reviewed &&
                attempts.every((y) => y.skill_digest === x.digest),
            )
          : [];
      return (
        <>
          {attempts.map((x) => (
            <small key={x.number}>
              {t("Attempt")} #{x.number} · {t(x.outcome)} · {t("Duration")}{" "}
              {x.ended === null ? "…" : Math.max(0, x.ended - x.started) + " s"}{" "}
              · {t(runtimeName(x.runtime?.split(" / ")[0] ?? p.record.runtime))}{" "}
              · {costFor(t, x.runtime ?? p.record.runtime, x.cost)}
              {x.input_tokens != null || x.output_tokens != null
                ? " · " +
                  t("Input tokens") +
                  " " +
                  (x.input_tokens ?? t("Unknown")) +
                  " · " +
                  t("Output tokens") +
                  " " +
                  (x.output_tokens ?? t("Unknown"))
                : null}
              {x.cache_write != null &&
                " · " + t("Cache writes") + " " + x.cache_write}
              {x.cache_read != null &&
                " · " + t("Cache reads") + " " + x.cache_read}
              {x.tokens != null &&
                (typeof x.tokens === "string"
                  ? /^[0-9]{1,20}$/.test(x.tokens)
                  : Number.isSafeInteger(x.tokens)) &&
                " · " + t("Tokens") + " · " + x.tokens}
            </small>
          ))}
          <Supervise {...{ s, workspace, save }} r={current ?? p.record} />
          <Result
            key={p.record.id}
            s={s}
            workspace={workspace}
            record={
              current &&
              ["queued", "running", "supervising", "retry_wait"].includes(
                p.record.status,
              )
                ? current
                : p.record
            }
            save={save}
          />
          {current &&
            ["failed", "succeeded"].includes(current.status) &&
            revisions.map((revision) => (
              <details key={revision.id}>
                <summary>
                  {t("Propose skill revision")} · {revision.name}
                </summary>
                <Submit
                  command={(pick) => [
                    "skill",
                    {
                      id: revision.id,
                      run: current.id,
                      base: revision.digest,
                      ...pick("text", "input", "expected", "outcome"),
                    },
                  ]}
                  save={save}
                  key={JSON.stringify([
                    current.id,
                    revision.id,
                    revision.digest,
                  ])}
                  label="Propose skill revision"
                >
                  <small className="wide">
                    {revision.id} · {revision.digest}
                  </small>
                  <Field
                    name="text"
                    label="SKILL.md"
                    kind="area"
                    required
                    value={revision.text}
                  />
                  <CheckFields />
                  <ExpectedOutcome />
                </Submit>
              </details>
            ))}
        </>
      );
    }
    case "skill":
      return <SkillEditor record={p.record} {...{ s, save, workspace }} />;
    case "schedule":
      return (
        <ScheduleEditor record={p.record} {...{ s, save, open, workspace }} />
      );
    case "event":
      return (
        <>
          <dl className="facts">
            <dt>{t("Action")}</dt>
            <dd>{eventText(p.record.action)}</dd>
            <dt>{t("Actor")}</dt>
            <dd>{p.record.actor}</dd>
            <dt>{t("Time")}</dt>
            <dd>{stamp(p.record.at)}</dd>
            <dt>{t("Correlation ID")}</dt>
            <dd>{p.record.id}</dd>
            {"version" in p.record && typeof p.record.version === "string" && (
              <>
                <dt>{t("Version")}</dt>
                <dd>{p.record.version}</dd>
              </>
            )}
          </dl>
          <details>
            <summary>{t("Evidence")}</summary>
            <Json value={p.record} />
          </details>
        </>
      );
    case "response":
      return <Json value={p.value} />;
    case "flow":
      return <Workflow record={p.record} {...{ s, save }} />;
    case "post":
      return <Publication record={p.record} save={save} />;
    case "handoff":
      return <NewHandoff save={save} />;
    case "emergency":
      return (
        <>
          <p className="warn">
            <TriangleAlert />
            {t("Cancel active runs and pause new work?")}
          </p>
          <button className="danger" onClick={() => save("emergency", {})}>
            {t("Confirm")}
          </button>
        </>
      );
    case "note":
      return <MemoryEditor record={p.record} {...{ workspace, s, save }} />;
  }
}
export function lineChanges(before: string, after: string) {
  const left = before.replaceAll("\r\n", "\n").split("\n");
  const right = after.replaceAll("\r\n", "\n").split("\n");
  const lines: string[] = [];
  for (let i = 0; i < Math.max(left.length, right.length); i++) {
    if (left[i] === right[i]) lines.push("  " + left[i]);
    else {
      if (i < left.length) lines.push("- " + left[i]);
      if (i < right.length) lines.push("+ " + right[i]);
    }
  }
  return lines.join("\n");
}
