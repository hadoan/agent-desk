import { useState, type ReactNode } from "react";
import { Copy, Play, SquarePen, TriangleAlert } from "lucide-react";
import type { Agent, Task, Run, Skill, Schedule } from "./generated";
import type { Panel, Open } from "./navigation";
import {
  call,
  stamp,
  useRead,
  values,
  type Args,
  type Snapshot,
  type Save,
  type Start,
} from "./api";
import { Alert, Badge, Field, Json } from "./ui";
import { useText } from "./i18n";
import { Workflow, Publication } from "./Planning";
import { Supervise } from "./Connections";
type Props = {
  workspace: string;
  s: Snapshot;
  panel: Panel;
  open: Open;
  save: Save;
};

export function Submit({
  action,
  label = "Save",
  children,
  save,
  extra = {},
  confirm,
}: {
  action: string;
  label?: string;
  children?: ReactNode;
  save: Save;
  extra?: Args;
  confirm?: boolean;
}) {
  const t = useText();
  const [check, ask] = useState(false);
  return (
    <form
      className="fields"
      onChange={() => ask(false)}
      onSubmit={(e) => {
        e.preventDefault();
        const args = { ...values(e.currentTarget), ...extra };
        if ((confirm || args.status === "deleted") && !check) {
          ask(true);
          return;
        }
        void save(action, args);
      }}
    >
      {children}
      <div className="actions wide">
        {check && (
          <button type="button" onClick={() => ask(false)}>
            {t("Cancel")}
          </button>
        )}
        <button className={check ? "danger" : "primary"}>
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
function AgentEditor({
  record: a,
  s,
  save,
  open,
  human,
}: { record?: Agent; human?: boolean } & Pick<Props, "s" | "save" | "open">) {
  const t = useText();
  const last = s.runs.filter((r) => r.agent === a?.id).at(-1);
  if (a?.id === "owner") return <Json value={a} />;
  const skills = Array.from(
    new Set(s.skills.filter((sk) => sk.reviewed).map((sk) => sk.id)),
  );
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
              {t("Activity")} · {last.status}
            </button>
          )}
        </div>
      )}
      <Submit
        save={save}
        action="agent"
        extra={human ? { kind: "human", runtime: "manual" } : { kind: "agent" }}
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
            <Field
              name="runtime"
              label="Runtime"
              value={a?.runtime || "manual"}
              options={[
                "manual",
                "demo",
                "demo-cli",
                "demo-local",
                "demo-failure",
                "demo-timeout",
                "demo-partial",
                "demo-malformed",
                "demo-tool",
              ]}
              required
            />
            <Field
              name="skill"
              label="Skill"
              value={a?.skill ?? skills[0]}
              options={skills}
            />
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
            action="grant"
            save={save}
            label="Grant"
            extra={{ id: a.id }}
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
              action="revoke"
              save={save}
              label="Revoke"
              extra={{ id: a.id }}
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
    <Submit action="task" save={save}>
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
  const t = useText();
  const [agent, pick] = useState(
    a.owner || s.agents.find((x) => x.kind === "agent")?.id || "",
  );
  const person = s.agents.find((x) => x.id === agent);
  const [preview, show] = useState<{
    input: string;
    runtime: string;
    plan: string;
  }>();
  const [error, fail] = useState<unknown>();
  const [key] = useState(() => crypto.randomUUID());
  const args = { agent, task: a.id };
  const [checking, setChecking] = useState(false);
  async function inspect() {
    setChecking(true);
    show(undefined);
    fail(undefined);
    try {
      show(
        await call(workspace, "preview", {
          ...args,
          runtime: person?.runtime ?? "",
          key,
        }),
      );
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
          a.priority,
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
      {a.status !== "done" && (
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
                    disabled={checking}
                  >
                    {t("Preview")} · {person.runtime}
                  </button>
                )}
              </>
            )}
          </div>
          <Alert error={error} />
          {preview && (
            <div className="block">
              <Badge>{preview.runtime}</Badge>
              <p>
                {t(
                  preview.runtime === "manual"
                    ? "This handoff is manual. Check the destination before sharing."
                    : "Demo only",
                )}
              </p>
              <small>
                {t("Skill")} · {person?.skill} &nbsp; / &nbsp;{" "}
                {t("Tool access")} · {t("No tools")}
              </small>
              <Json value={preview.input} />
              <button
                className="primary"
                disabled={s.paused}
                onClick={() =>
                  save("start", {
                    ...args,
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
          <details>
            <summary>{t("Hand off")}</summary>
            <Submit
              action="handoff"
              save={save}
              extra={{ task: a.id }}
              label="Hand off"
            >
              <Field
                name="agent"
                label="Agent"
                options={s.agents.map((x) => x.id)}
                required
              />
              <Field name="due" label="Due" kind="date" />
              <Field name="text" label="Message" kind="area" required />
            </Submit>
          </details>
        </>
      )}
      {s.runs
        .filter((r) => r.task === a.id)
        .reverse()
        .map((r) => (
          <button
            className="row"
            key={r.id}
            onClick={() => open({ kind: "run", record: r })}
          >
            {stamp(r.created)} · {r.runtime} <Badge>{r.status}</Badge>
          </button>
        ))}
    </>
  );
}
function Result({ record: r, save }: { record: Run; save: Save }) {
  const t = useText();
  const { id, fingerprint } = r;
  return (
    <>
      <div className="actions">
        <strong>
          {r.task} · {r.agent}
        </strong>
        <Badge>{r.runtime}</Badge>
        <Badge>{r.status}</Badge>
        <Badge>{r.decision}</Badge>
      </div>
      <small>
        {id} · {stamp(r.created)} · #{r.attempt}
      </small>
      <details open={r.status === "manual"}>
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
      {r.status === "manual" && (
        <Submit
          action="result"
          save={save}
          extra={{ id }}
          label="Submit result"
        >
          <Field name="text" label="Result" kind="area" required />
        </Submit>
      )}
      {r.text && (
        <>
          <h3>{t("Result")}</h3>
          <Json value={r.text} />
        </>
      )}
      {r.decision && (
        <>
          <p>
            {t("Destination")} · {r.destination}
          </p>
          <p>
            {t("Manual delivery only")} · {t("Cost unknown")}
          </p>
          <small>
            {t(r.expires * 1000 > Date.now() ? "Expires" : "Expired")} ·{" "}
            {stamp(r.expires)} · {fingerprint}
          </small>
        </>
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
          <Submit action="edit" save={save} extra={{ id, fingerprint }}>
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
          action="receipt"
          save={save}
          extra={{ id, fingerprint }}
          label="Record receipt"
        >
          <Field name="text" label="Receipt" required />
        </Submit>
      )}
      {r.receipt && <Json value={r.receipt} />}
    </>
  );
}
function SkillEditor({
  record: a,
  s,
  save,
}: { record?: Skill } & Pick<Props, "s" | "save">) {
  const t = useText();
  const [source, choose] = useState(a?.path ? "Import folder" : "SKILL.md");
  const manifest = a ? s.manifests?.[a.digest] : undefined;
  const other = s.skills.filter(
    (x) => x.id === a?.id && x.digest !== a?.digest,
  );
  const attempts =
    s.attempts?.filter((x) => x.skill_digest === a?.digest) ?? [];
  return (
    <>
      {a && (
        <>
          <Badge>{a.reviewed ? "reviewed" : "unreviewed"}</Badge>
          <small>{a.digest}</small>
          {manifest && (
            <details>
              <summary>{t("Package details")}</summary>
              <Json value={manifest} />
            </details>
          )}
          <p>
            {a.path || "Agent Desk"} · {t("Text only")}
          </p>
          <p>
            {t("Successful attempts")} ·{" "}
            {attempts.filter((x) => x.outcome === "succeeded").length} /{" "}
            {attempts.length} · {t("Cost unknown")}
          </p>
          <Json value={a.text} />
          {attempts.length > 0 && (
            <details>
              <summary>{t("Activity")}</summary>
              {attempts.map((x) => (
                <p key={x.run + x.number}>
                  {stamp(x.started)} · {x.run} · #{x.number} · {x.outcome}
                </p>
              ))}
            </details>
          )}
          {a.reviewed && (
            <>
              <button onClick={() => save("export-skill", { id: a.id })}>
                {t("Export")} · SKILL.md
              </button>
              <details>
                <summary>{t("Export")} · .adskill</summary>
                <p>{t("Unencrypted. Includes scripts and assets.")}</p>
                <Submit
                  save={save}
                  action="archive-skill"
                  label="Export"
                  confirm
                  extra={{ id: a.id, digest: a.digest }}
                >
                  <Field name="parent" label="Destination folder" required />
                </Submit>
              </details>
              <details>
                <summary>{t("Demo inclusion test")}</summary>
                <Submit
                  action="skill-test"
                  save={save}
                  extra={{ id: a.id }}
                  label="Preview"
                >
                  <Field name="input" label="Input" required />
                  <Field name="expected" label="Expected text" required />
                </Submit>
              </details>
            </>
          )}
          {!a.reviewed && manifest?.mode === "incompatible" && (
            <p role="alert">{t("Unsupported tool requirement")}</p>
          )}
          {!a.reviewed && manifest?.mode !== "incompatible" && (
            <button
              className="primary"
              onClick={() =>
                save("review-skill", { id: a.id, digest: a.digest })
              }
            >
              {t("Review")} · {t("Approve")}
            </button>
          )}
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
      <details>
        <summary>{t("Discover skills")}</summary>
        <Submit save={save} action="discover" label="Preview">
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
      <Submit action="skill" save={save}>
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
              action="unschedule"
              save={save}
              extra={{ id: a.id }}
              label="Remove"
              confirm
            />
          </div>
          <Starts workspace={workspace} id={a.id} />
        </>
      )}
      <Submit action="schedule" save={save}>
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
  const { data, error } = useRead<Start[]>(workspace, "next", { id });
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
  switch (p.kind) {
    case "agent":
      return (
        <AgentEditor record={p.record} human={p.human} {...{ s, save, open }} />
      );
    case "task":
      return <TaskEditor record={p.record} {...{ s, save }} />;
    case "work":
      return <Work record={p.record} {...{ workspace, s, open, save }} />;
    case "run": {
      const current = s.runs.find((x) => x.id === p.record.id);
      const source = s.attempts?.find((x) => x.run === p.record.id);
      const revision = s.skills.find((x) => x.digest === source?.skill_digest);
      return (
        <>
          {s.attempts
            ?.filter((x) => x.run === p.record.id)
            .map((x) => (
              <small key={x.number}>
                {t("Attempt")} #{x.number} · {t(x.outcome)} · {t("Duration")}{" "}
                {x.ended === null
                  ? "…"
                  : Math.max(0, x.ended - x.started) + " s"}{" "}
                · {t("Cost unknown")}
              </small>
            ))}
          <Supervise {...{ s, workspace, save }} r={current ?? p.record} />
          <Result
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
          {revision &&
            current &&
            ["failed", "succeeded"].includes(current.status) && (
              <details>
                <summary>
                  {t("Propose skill revision")} · {revision.name}
                </summary>
                <Submit action="skill" save={save} extra={{ id: revision.id }}>
                  <Field
                    name="text"
                    label="SKILL.md"
                    kind="area"
                    required
                    value={
                      revision.text.trimEnd() +
                      "\n\n## " +
                      t("Example") +
                      " · " +
                      current.task +
                      "\n" +
                      t("Expected text") +
                      "\n"
                    }
                  />
                </Submit>
              </details>
            )}
        </>
      );
    }
    case "skill":
      return <SkillEditor record={p.record} {...{ s, save }} />;
    case "schedule":
      return (
        <ScheduleEditor record={p.record} {...{ s, save, open, workspace }} />
      );
    case "event":
      return <Json value={p.record} />;
    case "response":
      return <Json value={p.value} />;
    case "flow":
      return <Workflow record={p.record} {...{ s, save }} />;
    case "post":
      return <Publication record={p.record} save={save} />;
    case "emergency":
      return (
        <>
          <p className="warn">
            <TriangleAlert />
            {t("Cancel active runs and pause new work?")}
          </p>
          <button className="danger" onClick={() => save("emergency")}>
            {t("Confirm")}
          </button>
        </>
      );
    case "note": {
      const a = p.record;
      return (
        <>
          {a && (
            <div className="actions">
              <button onClick={() => save("note-history", { id: a.id })}>
                {t("History")}
              </button>
              {["markdown", "json"].map((format) => (
                <button
                  key={format}
                  onClick={() =>
                    save("export-memory", { scope: a.scope, format })
                  }
                >
                  {t("Export")} · {a.scope} · {format}
                </button>
              ))}
            </div>
          )}
          <Submit
            action="note"
            save={save}
            extra={a ? { version: String(s.note_versions?.[a.id] ?? 0) } : {}}
          >
            <Id record={a} />
            <Field
              name="scope"
              label="Scope"
              value={a?.scope || "private"}
              options={[
                "private",
                "shared",
                ...s.agents.filter((x) => x.kind === "agent").map((x) => x.id),
              ]}
              required
            />
            <Field name="source" label="Source" value={a?.source} required />
            <Field
              name="review_date"
              label="Archive for review (UTC)"
              kind="date"
              value={a ? s.review_dates?.[a.id] : ""}
            />
            <Field
              name="confidence"
              label="Confidence"
              value={a?.confidence || "medium"}
            />
            <Field
              name="status"
              label="Status"
              value={a?.status || "active"}
              options={["active", "proposed", "archived", "deleted"]}
              required
            />
            <Field
              name="pinned"
              label="Pinned"
              value={a?.pinned ?? false}
              options={["true", "false"]}
              required
            />
            <Field
              name="text"
              label="Note"
              kind="area"
              value={a?.text}
              required
            />
          </Submit>
        </>
      );
    }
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
