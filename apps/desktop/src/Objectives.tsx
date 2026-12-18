import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ArrowUpRight, Plus, Target } from "lucide-react";
import { call, useRead, values, type CommandArgs } from "./api";
import type { AgentMessage, ObjectiveBoard, ObjectiveView } from "./generated";
import type { Open } from "./navigation";
import { useStamp, useText } from "./i18n";
import { Alert, Badge } from "./ui";
import Harness from "./Harness";
import "./Objectives.css";

const maxRunLimit = 2 ** 32 - 1;

type Props = { receipt?: string; focus?: string; workspace: string; open: Open; paused: boolean };
type Brief = CommandArgs<"objective-preview">;
type Update = CommandArgs<"objective-update">;

function useChange(workspace: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (args: Update | CommandArgs<"objective-launch">) =>
      "operation" in args
        ? call(workspace, "objective-update", args)
        : call(workspace, "objective-launch", args),
    onSuccess: () =>
      client.invalidateQueries({
        queryKey: [workspace],
        predicate: ({ queryKey }) =>
          ["state", "objectives", "usage-report"].includes(String(queryKey[1])),
      }),
  });
}

function Assignments({ goal, open }: { goal: ObjectiveView; open?: Open }) {
  const t = useText();
  const [history, setHistory] = useState(false);
  const names = new Map(goal.steps.map((s) => [s.task.id, s.assigned]));
  return (
    <div className="assignments">
      {goal.steps.some((step) => step.selection) && (
        <button type="button" aria-expanded={history} onClick={() => setHistory(!history)}>
          {history ? t("Hide selection history") : t("Show selection history")}
        </button>
      )}
      {goal.steps.filter((step) => history || !step.selection).map(
        ({ task, runtime, stage, decision, report, planning }) => (
          <div key={task.id} className="assignment">
            <div>
              <strong>{task.owner || t("Unknown")}</strong>
              <small>{t(runtime)}</small>
              {planning && <small>{t("Assessment")}</small>}
            </div>
            <div className="grow">
              <details>
                <summary>{task.title}</summary>
                <p>{task.criteria}</p>
                {report && (
                  <p>
                    {t("Shared outcome")} · {report}
                  </p>
                )}
              </details>
              {task.dependencies && (
                <small>
                  {t("Dependencies")} ·{" "}
                  {task.dependencies
                    .split(",")
                    .map((id) => names.get(id) ?? id)
                    .join(", ")}
                </small>
              )}
            </div>
            <Badge>{stage}</Badge>
            <Badge>{decision}</Badge>
            {open && (
              <button
                aria-label={t("Open task") + " · " + task.title}
                onClick={() => open({ kind: "work", record: task })}
              >
                <ArrowUpRight size={16} />
              </button>
            )}
          </div>
        ),
      )}
    </div>
  );
}

function Creator({
  workspace,
  board,
  paused,
  close,
}: {
  workspace: string;
  board: ObjectiveBoard;
  paused: boolean;
  close: () => void;
}) {
  const t = useText();
  const change = useChange(workspace);
  const review = useMutation({
    mutationFn: (args: Brief) => call(workspace, "objective-preview", args),
  });
  const plan = review.data;
  const busy = review.isPending || change.isPending;
  return (
    <section className="card objective">
      <header>
        <h2>{t("New objective")}</h2>
        <button disabled={busy} onClick={close}>
          {t("Cancel")}
        </button>
      </header>
      <form
        onChange={() => {
          review.reset();
          change.reset();
        }}
        onSubmit={(e) => {
          e.preventDefault();
          if (busy) return;
          const form = e.currentTarget;
          const fields = values(form)(
            "title",
            "metric",
            "base",
            "context",
            "target",
            "lead",
            "due",
            "limit",
          );
          review.mutate({
            ...fields,
            supervised: String(new FormData(form).has("supervised")),
          });
        }}
      >
        <fieldset disabled={busy} className="objective-grid">
          <label className="stretch">
            {t("Title")}
            <input name="title" required maxLength={160} />
          </label>
          <label>
            {t("Metric")}
            <input name="metric" required maxLength={40} />
          </label>
          <label>
            {t("Comparison metric (optional)")}
            <input name="base" maxLength={40} />
          </label>
          <label className="stretch">
            {t("Context, constraints and open questions")}
            <input name="context" maxLength={2000} />
          </label>
          <label>
            {t("Target count")}
            <input type="number" min={1} max={1000000} name="target" required />
          </label>
          <label>
            {t("Lead agent")}
            <select name="lead" required>
              {board.leads.map((id) => (
                <option key={id}>{id}</option>
              ))}
            </select>
          </label>
          <label>
            {t("Deadline (UTC)")}
            <input
              type="date"
              name="due"
              required
              defaultValue={board.sunday}
              min={board.today}
            />
          </label>
          <label>
            {t("Run limit")}
            <input type="number" name="limit" min={1} max={maxRunLimit} required />
          </label>
          <label className="stretch check">
            <input type="checkbox" name="supervised" />
            {t(
              "Allow supervised provider requests. Each send requires separate approval and may incur charges.",
            )}
          </label>
        </fieldset>
        <p>
          {t(
            "The lead assesses the objective first. Only active team members using Manual or authorized Codex and human teammates can receive assignments.",
          )}
        </p>
        {!plan && (
          <button className="primary" disabled={busy}>
            {t("Preview brief")}
          </button>
        )}
      </form>
      <Alert error={review.error || change.error} />
      {plan && review.variables && (
        <>
          <h3>
            {t("Assignments")} · {plan.steps.length}
          </h3>
          <Assignments goal={plan} />
          <p className="warn">
            {t(
              "Only the lead gets this brief. Open the task to send it for review or import a response. Nobody else starts until you approve and delegate.",
            )}
          </p>
          <button
            className="primary"
            disabled={busy || paused}
            onClick={() => {
              if (review.variables)
                change.mutate(
                  {
                    ...review.variables,
                    confirm: "delegate",
                    fingerprint: plan.fingerprint,
                  },
                  { onSuccess: close, onError: () => review.reset() },
                );
            }}
          >
            {t("Prepare lead assessment")}
          </button>
        </>
      )}
    </section>
  );
}

// Reserved participants of the objective group chat, as the engine names them.
const TEAM = "team";
const OWNER = "owner";

function Conversation({
  workspace,
  goal,
  paused,
}: Omit<Props, "open"> & { goal: ObjectiveView }) {
  const t = useText();
  const stamp = useStamp();
  const client = useQueryClient();
  const [reply, setReply] = useState<AgentMessage>();
  const [sender, setSender] = useState(OWNER);
  const [recipient, setRecipient] = useState(TEAM);
  const [final, setFinal] = useState(false);
  const [body, setBody] = useState("");
  const messages = goal.messages ?? [];
  const team = goal.eligible ?? [];
  // An agent that already uses the reserved ID keeps its direct messages.
  const grouped = !team.includes(TEAM);
  const shared = (m: AgentMessage) => grouped && m.to === TEAM;
  // A direct reply reverses its participants. A group reply stays in the
  // group and may come from the owner or any other teammate.
  const direct = reply && !shared(reply);
  const senders = [...(grouped ? [OWNER] : []), ...team].filter(
    (id) => id !== reply?.from,
  );
  const from = direct
    ? reply.to
    : senders.includes(sender)
      ? sender
      : senders[0];
  const recipients = [
    ...(grouped ? [TEAM] : []),
    ...(from === OWNER ? [] : team.filter((id) => id !== from)),
  ];
  const to = reply
    ? direct
      ? reply.from
      : TEAM
    : recipients.includes(recipient)
      ? recipient
      : recipients[0];
  const closing = grouped && to === TEAM && from === goal.lead;
  const plan = closing && final;
  const name = (id: string) =>
    grouped && id === TEAM
      ? t("Whole team")
      : grouped && id === OWNER
        ? t("Workspace owner")
        : id;
  const send = useMutation({
    mutationFn: (args: CommandArgs<"message-send">) =>
      call(workspace, "message-send", args),
    onSuccess: () => {
      setBody("");
      setFinal(false);
      setReply(undefined);
      return client.invalidateQueries({ queryKey: [workspace, "objectives"] });
    },
  });
  if (!messages.length && team.length < 2) return null;
  const writable = !paused && goal.status === "active" && team.length > 1;
  return (
    <details className="task-selection">
      <summary>
        {t("Agent conversation")} · {messages.length}
      </summary>
      <p>
        {t(
          "Internal messages give teammates context for their next decision. They do not assign work or contact anyone outside this workspace.",
        )}
      </p>
      {grouped && (
        <small>
          {t(
            "Messages to the whole team form this objective's group chat. Every eligible agent reads it before its next decision. The lead closes a discussion with the final plan.",
          )}
        </small>
      )}
      {writable && (
        <form
          className="objective-grid"
          onSubmit={(e) => {
            e.preventDefault();
            if (send.isPending || !body.trim()) return;
            send.mutate({
              objective: goal.id,
              from,
              to,
              text: body,
              ...(reply ? { reply: reply.id } : {}),
              ...(plan ? { plan: "true" } : {}),
            });
          }}
        >
          {reply && (
            <div className="wide">
              <p>
                {t("Reply")} · {name(from)} → {name(to)}
              </p>
              <blockquote>{reply.text}</blockquote>
              <button type="button" onClick={() => setReply(undefined)}>
                {t("Cancel")}
              </button>
            </div>
          )}
          {!direct && (
            <label>
              {t("From agent")}
              <select value={from} onChange={(e) => setSender(e.target.value)}>
                {senders.map((id) => (
                  <option key={id} value={id}>
                    {name(id)}
                  </option>
                ))}
              </select>
            </label>
          )}
          {!reply && (
            <label>
              {t("To agent")}
              <select value={to} onChange={(e) => setRecipient(e.target.value)}>
                {recipients.map((id) => (
                  <option key={id} value={id}>
                    {name(id)}
                  </option>
                ))}
              </select>
            </label>
          )}
          {closing && (
            <label className="wide">
              <input
                type="checkbox"
                checked={final}
                onChange={(e) => setFinal(e.target.checked)}
                disabled={send.isPending}
              />{" "}
              {t("Post as the final plan")}
            </label>
          )}
          <label className="wide">
            {t("Manual message")}
            <textarea
              value={body}
              onChange={(e) => setBody(e.target.value)}
              rows={plan ? 8 : 3}
              required
              maxLength={plan ? 4000 : 1200}
              disabled={send.isPending}
            />
          </label>
          <button className="primary" disabled={!body.trim() || send.isPending}>
            {t("Send internally")}
          </button>
        </form>
      )}
      <Alert error={send.error} focus />
      {goal.plan && (
        <article className="selection-row team-plan">
          <div className="actions">
            <strong>{t("Final plan")}</strong>
            <small>
              <bdi>{goal.plan.from}</bdi> · {stamp(goal.plan.at)}
            </small>
          </div>
          <p className="objective-advice">{goal.plan.text}</p>
          <small>
            {t(
              "A plan coordinates the team. It assigns no task and grants no authority.",
            )}
          </small>
        </article>
      )}
      {[...messages].reverse().map((m) => {
        const parent = messages.find((x) => x.id === m.reply);
        return (
          <article className="selection-row" key={m.id}>
            <div className="actions">
              <strong>
                <bdi>{name(m.from)}</bdi> → <bdi>{name(m.to)}</bdi>
              </strong>
              {m.plan && (
                <Badge>
                  {t(m.id === goal.plan?.id ? "Final plan" : "Earlier plan")}
                </Badge>
              )}
              <small>
                {stamp(m.at)} · {t(m.run ? "Agent decision" : "Manual message")}
              </small>
              {writable &&
                (shared(m) ||
                  (team.includes(m.from) && team.includes(m.to))) && (
                  <button disabled={send.isPending} onClick={() => setReply(m)}>
                    {t("Reply")}
                  </button>
                )}
            </div>
            {parent && <blockquote>{parent.text}</blockquote>}
            <p className="objective-advice">{m.text}</p>
          </article>
        );
      })}
    </details>
  );
}

function TaskSelection({
  workspace,
  goal,
  paused,
  open,
}: Props & { goal: ObjectiveView }) {
  const t = useText();
  const stamp = useStamp();
  const client = useQueryClient();
  const [confirm, setConfirm] = useState(false);
  const change = useMutation({
    mutationFn: (
      args: CommandArgs<"autonomy-enable"> | CommandArgs<"autonomy-disable">,
    ) =>
      "limit" in args
        ? call(workspace, "autonomy-enable", args)
        : call(workspace, "autonomy-disable", args),
    onSuccess: () => {
      setConfirm(false);
      return client.invalidateQueries({ queryKey: [workspace] });
    },
  });
  const controls = goal.autonomy ?? [];
  const available =
    goal.eligible?.filter(
      (id) => !controls.some((c) => c.enabled && c.agent === id),
    ) ?? [];
  const capacity = goal.limit - goal.used;
  if (!controls.length && (!available.length || goal.status !== "active"))
    return null;
  return (
    <details className="task-selection">
      <summary>
        {t("Autonomous task selection")} ·{" "}
        {controls.filter((c) => c.enabled).length} {t("active")}
      </summary>
      <p>
        {t(
          "An idle agent can choose an open task for this objective or wait. A valid choice claims the task and prepares work automatically. Each decision and each task costs one run.",
        )}
      </p>
      <small>
        {t(
          "Agents can respond once to new messages while the evidence stays the same. Further replies wait for new work, results or manual input. Automatic Codex requests require team authorization in the CLI.",
        )}
      </small>
      {controls.map((c) => {
        const step = goal.steps.find((s) => s.run_id === c.selection);
        const task = goal.steps.find((s) => s.task.id === c.task);
        return (
          <div key={c.agent} className="selection-row">
            <div className="actions">
              <strong>{c.agent}</strong>
              <Badge>{c.state === "standby" ? t("Delegated work only") : c.state}</Badge>
              {c.enabled && c.decision_lead && (
                <small>
                  {t("Decision lead")} · {c.decision_lead}
                </small>
              )}
              {task && c.decision_lead && task.assigned !== c.agent && (
                <small>
                  {t("Assigned to")} · {task.assigned}
                </small>
              )}
              {c.enabled && c.can_create && <Badge>{t("May create tasks")}</Badge>}
              {c.codex_until && (
                <small>
                  {c.enabled ? t("Automatic Codex until") : "Codex"}{" "}
                  {c.enabled && stamp(c.codex_until)}
                </small>
              )}
              {c.codex_budget != null && (
                <small>
                  {t("Codex run ceiling")} · {c.codex_budget}
                </small>
              )}
              {c.state === "standby" ? null : c.until_budget ? (
                <small>
                  {t("Shared runs left")} · {c.remaining}
                </small>
              ) : (
                <small>
                  {t("Decisions left")} · {c.enabled ? c.remaining : 0}
                </small>
              )}
            </div>
            {c.reason && <p>{c.reason}</p>}
            {c.state === "blocked" && !c.task && (
              <small>
                {t(
                  "No claim was made. Check the decision, available tasks, permissions and limits before enabling again.",
                )}
              </small>
            )}
            <div className="actions">
              {step && (
                <button
                  onClick={() => open({ kind: "work", record: step.task })}
                >
                  {t("Open decision")}
                </button>
              )}
              {task && (
                <button
                  onClick={() => open({ kind: "work", record: task.task })}
                >
                  {t("Open task")} · {task.task.id}
                </button>
              )}
              {c.enabled && (
                <button
                  disabled={change.isPending}
                  onClick={() =>
                    change.mutate({ agent: c.agent, objective: goal.id })
                  }
                >
                  {t("Stop selection")}
                </button>
              )}
            </div>
          </div>
        );
      })}
      {goal.status === "active" &&
        available.length > 0 &&
        (capacity < 2 ? (
          <p>
            {t(
              "At least two remaining runs are needed to start selection.",
            )}
          </p>
        ) : (
          <form
            className="objective-grid"
            key={available.join()}
            onChange={() => setConfirm(false)}
            onSubmit={(e) => {
              e.preventDefault();
              if (!confirm) {
                setConfirm(true);
                return;
              }
              change.mutate({
                objective: goal.id,
                confirm: "select",
                ...values(e.currentTarget)("agent", "limit"),
              });
            }}
          >
            <label>
              {t("Selecting agent")}
              <select name="agent" required>
                {available.map((id) => (
                  <option key={id} value={id}>
                    {id}
                  </option>
                ))}
              </select>
            </label>
            <label>
              {t("Decision limit")}
              <input
                name="limit"
                type="number"
                defaultValue="1"
                min="1"
                max="32"
                required
              />
            </label>
            <button className="primary" disabled={paused || change.isPending}>
              {t(confirm ? "Confirm automatic claims" : "Enable selection")}
            </button>
          </form>
        ))}
      <Alert error={change.error} focus />
    </details>
  );
}

function Goal({
  receipt,
  goal: g,
  workspace,
  paused,
  open,
  today,
}: Props & { goal: ObjectiveView; today: string }) {
  const t = useText();
  const stamp = useStamp();
  const change = useChange(workspace);
  const [confirm, setConfirm] = useState("");
  const [channel, select] = useState("");
  const [newLimit, setNewLimit] = useState("");
  const limitKey = `increase-limit/${g.fingerprint}/${newLimit}`;
  const latest = new Map(g.observations.map((o) => [o.channel, o]));

  const active = g.status === "active";
  const busy = change.isPending;
  const activity = g.activity;
  const current = latest.get(channel);
  const args = { id: g.id, fingerprint: g.fingerprint };
  const planner = g.steps.filter((s) => s.planning).at(-1);
  const reports = g.steps.filter(
    (s) =>
      !s.planning &&
      !s.selection &&
      s.task.status === "claimed" &&
      s.task.owner === s.assigned,
  );
  const action = (
    operation: "delegate" | "cancel" | "advance",
    label: string,
  ) => {
    const checked = confirm === operation + g.fingerprint;
    return (
      <button
        disabled={busy || (paused && operation !== "cancel")}
        className={operation === "cancel" ? "danger" : ""}
        onClick={() => {
          if (!checked && operation !== "advance") {
            setConfirm(operation + g.fingerprint);
            return;
          }
          setConfirm("");
          change.mutate({
            ...args,
            operation,
            confirm:
              operation === "delegate"
                ? "delegate"
                : operation === "advance"
                  ? "prepare"
                  : "cancel",
          });
        }}
      >
        {checked ? t("Confirm") + " · " + label : label}
      </button>
    );
  };
  return (
    <section className="card objective">
      <header>
        <div>
          <h2>{g.title}</h2>
          <small>
            {g.lead} · {t("Deadline (UTC)")} {g.due}
          </small>
        </div>
        <Badge>{g.status}</Badge>
      </header>
      {receipt && <Harness receipt={receipt} workspace={workspace} goal={g} paused={paused} />}
      <div className="objective-progress">
        <strong>
          {g.progress ?? t("Unknown")} / {g.target} {g.metric}
        </strong>
        {g.progress != null && (
          <>
            <progress
              aria-label={g.title}
              value={Math.min(g.progress, g.target)}
              max={g.target}
            />
            <b>{Math.round((g.progress / g.target) * 100)}%</b>
          </>
        )}
      </div>
      <div className="objective-numbers">
        {g.base && (
          <div>
            {g.base}
            <b>{g.sample || "—"}</b>
          </div>
        )}
        <div>
          {t("Tasks complete")}
          <b>
            {activity.completed_tasks} / {activity.work_tasks}
          </b>
        </div>
        <div>
          {t("Work runs")}
          <b>{activity.work_runs}</b>
          <small>{t("Task selections")} · {activity.selection_runs}</small>
          <br />
          <small>{t("Lead assessments")} · {activity.planning_runs}</small>
        </div>
        <div>
          {t("Run limit")}
          <b>
            {g.used} / {g.limit}
          </b>
        </div>
        <div>
          {t("Reported tokens")}
          <b>{g.usage.tokens}</b>
        </div>
        <div>
          {t("Estimated API cost (USD)")}
          <b>{g.usage.estimated_usd ?? "—"}</b>
          <small>
            {t("Priced requests")} · {g.usage.priced} / {g.usage.requests}
          </small>
        </div>
      </div>
      {active && (
        <div className="objective-brief">
          <strong>
            {t("Daily brief")} · {today} UTC
          </strong>
          <p>
            {t("Remaining")} ·{" "}
            {g.progress == null
              ? t("Unknown")
              : Math.max(0, g.target - g.progress)}{" "}
            {g.metric} · {t("Days left")} · {g.days_left} ·{" "}
            {t("Needed per day")} · {g.daily_target ?? t("Unknown")}
          </p>
          {planner && planner.task.status !== "done" && (
            <>
              <button
                type="button"
                onClick={() => open({ kind: "work", record: planner.task })}
              >
                {t("Open lead assessment")} · {g.lead}
              </button>
              {g.invalid_plan && (
                <p className="warn">
                  {t(
                    "The response cannot be delegated. Check the decision format, eligible team and dependencies, or request another assessment.",
                  )}
                </p>
              )}
              {g.advice && (
                <>
                  <h3>{t("Lead recommendation")}</h3>
                  <p className="objective-advice">{g.advice}</p>
                </>
              )}
              {!!g.proposed.length && (
                <>
                  <h3>{t("Proposed assignments")}</h3>
                  {g.proposed.map((task) => (
                    <div key={task.id} className="objective-proposal">
                      <strong>
                        {task.owner} · {task.title}
                      </strong>
                      <p>{task.criteria}</p>
                      {task.dependencies && (
                        <small>
                          {t("Dependencies")} ·{" "}
                          {task.dependencies
                            .split(",")
                            .map(
                              (id) =>
                                g.proposed.find((item) => item.id === id)
                                  ?.title,
                            )
                            .join(", ")}
                        </small>
                      )}
                    </div>
                  ))}
                  {g.can_delegate ? (
                    action("delegate", t("Delegate reviewed work"))
                  ) : (
                    <p>
                      {t(
                        "Approve the lead draft before delegating. Check the run limit, permissions and expiry.",
                      )}
                    </p>
                  )}
                </>
              )}
            </>
          )}
          {g.limit < maxRunLimit && (
            <details>
              <summary>{t("Increase run limit")}</summary>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  if (confirm !== limitKey) {
                    setConfirm(limitKey);
                    return;
                  }
                  setConfirm("");
                  change.mutate(
                    {
                      ...args,
                      operation: "increase-limit",
                      limit: newLimit,
                      confirm: "increase-limit",
                    },
                    { onSuccess: () => setNewLimit("") },
                  );
                }}
              >
                <label>
                  {t("New total run limit")}
                  <input
                    type="number"
                    required
                    min={g.limit + 1}
                    max={maxRunLimit}
                    value={newLimit}
                    onChange={(e) => {
                      setNewLimit(e.target.value);
                      setConfirm("");
                    }}
                  />
                </label>
                <small>
                  {t("Previous runs still count. Stopped agents need a new authorization.")}
                </small>
                <button disabled={busy || paused}>
                  {confirm === limitKey
                    ? `${t("Confirm")} · ${g.limit} → ${newLimit}`
                    : t("Review limit")}
                </button>
              </form>
            </details>
          )}
          {g.used < g.limit && (
            <details>
              <summary>{t("Ask the lead to reassess")}</summary>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  change.mutate({
                    ...args,
                    operation: "reassess",
                    confirm: "prepare",
                    ...values(e.currentTarget)("evidence"),
                  });
                }}
              >
                <label>
                  {t("New information or answer")}
                  <input required maxLength={1500} name="evidence" />
                </label>
                <button disabled={busy || paused}>
                  {t("Replace the current assessment")}
                </button>
              </form>
            </details>
          )}
        </div>
      )}
      <Alert error={change.error} focus />
      <details>
        <summary>
          {t("Results by channel")} · {latest.size}
        </summary>
        {[...latest.values()].map((o) => (
          <div className="assignment" key={o.channel}>
            <strong>{o.channel}</strong>
            <span>
              {o.count} {g.metric}
            </span>
            {g.base && (
              <span>
                {g.base} · {o.sample || "—"}
              </span>
            )}
            <span>
              {o.sample ? ((o.count * 100) / o.sample).toFixed(1) + "%" : "—"}
            </span>
          </div>
        ))}
        {!!g.observations.length && (
          <details>
            <summary>
              {t("Evidence")} · {g.observations.length}
            </summary>
            {g.observations
              .slice()
              .reverse()
              .map((o, i) => (
                <p key={i}>
                  {stamp(o.at)} · {o.channel} · {o.count} {g.metric} ·{" "}
                  {g.base && (
                    <>
                      {o.sample} {g.base} ·{" "}
                    </>
                  )}
                  {o.evidence}
                </p>
              ))}
          </details>
        )}
      </details>
      {(active || g.status === "achieved") && today <= g.due && (
        <details>
          <summary>{t("Record progress")}</summary>
          <p>
            {t(
              "Enter cumulative totals for this channel. A new entry replaces its earlier counts. Count each result once across all channels.",
            )}
          </p>
          <form
            className="objective-grid"
            onSubmit={(e) => {
              e.preventDefault();
              const fields = values(e.currentTarget)(
                "count",
                "sample",
                "evidence",
              );
              change.mutate({
                ...args,
                operation: "record",
                channel,
                ...fields,
              });
            }}
          >
            <label>
              {t("Channel")}
              <input
                value={channel}
                onChange={(e) => select(e.target.value)}
                required
                maxLength={64}
                list={g.id + "-sources"}
              />
              <datalist id={g.id + "-sources"}>
                {[...latest.keys()].map((x) => (
                  <option key={x} value={x} />
                ))}
              </datalist>
            </label>
            <label>
              {t("Verified total")}
              <input
                key={channel + "-count" + g.observations.length}
                name="count"
                type="number"
                defaultValue={current?.count}
                required
                min={0}
                max={1000000}
              />
            </label>
            <label hidden={!g.base}>
              {g.base}
              <input
                key={channel + "-sample" + g.observations.length}
                name="sample"
                type="number"
                defaultValue={current?.sample ?? 0}
                min={0}
                max={10000000}
                required
              />
            </label>
            <label className="stretch">
              {t("Evidence reference")}
              <input
                key={channel + "-source" + g.observations.length}
                required
                maxLength={200}
                name="evidence"
              />
            </label>
            <button className="primary" disabled={paused || busy}>
              {t("Save progress")}
            </button>
          </form>
        </details>
      )}
      <h3>{t("Assignments")}</h3>
      <small>
        {t(
          "Open a task to review its run. Mark it complete to prepare dependent work.",
        )}
      </small>
      {!receipt && <Harness workspace={workspace} goal={g} paused={paused} />}
      <TaskSelection {...{ workspace, open, paused }} goal={g} />
      <Conversation {...{ workspace, paused }} goal={g} />
      <Assignments goal={g} open={open} />
      {active && reports.length > 0 && (
        <details>
          <summary>{t("Share an outcome and complete a task")}</summary>
          <p>
            {t(
              "Only share approved information. The lead and dependent tasks receive this summary.",
            )}
          </p>
          <form
            className="objective-grid"
            key={reports.map((s) => s.task.id).join()}
            onSubmit={(e) => {
              e.preventDefault();
              change.mutate({
                ...args,
                operation: "report",
                confirm: "complete",
                ...values(e.currentTarget)("task", "evidence"),
              });
            }}
          >
            <label>
              {t("Task")}
              <select name="task" required>
                {reports.map((s) => (
                  <option key={s.task.id} value={s.task.id}>
                    {s.assigned} · {s.task.title}
                  </option>
                ))}
              </select>
            </label>
            <label className="stretch">
              {t("Shared outcome")}
              <input name="evidence" maxLength={1000} required />
            </label>
            <button disabled={paused || busy}>{t("Share and complete")}</button>
          </form>
        </details>
      )}
      <div className="actions">
        {active &&
          g.used < g.limit &&
          action("advance", t("Prepare ready tasks"))}
        {active && action("cancel", t("Cancel objective"))}
        {confirm && (
          <button onClick={() => setConfirm("")}>{t("Cancel")}</button>
        )}
      </div>
    </section>
  );
}

export default function Objectives(props: Props) {
  const t = useText();
  const board = useRead(props.workspace, ["objectives", {}], 5000);
  const [creating, create] = useState<boolean>();
  if (!board.data)
    return board.error ? (
      <Alert error={board.error} />
    ) : (
      <p role="status">{t("Loading…")}</p>
    );
  const data = board.data;
  const editing = creating ?? !data.objectives.length;
  return (
    <div className="objective-page">
      <Alert error={board.error} />
      {!data.leads.length ? (
        <p>
          {t(
            "Set an active agent to Manual or Codex in Agents. Demo responses cannot plan objectives.",
          )}
        </p>
      ) : editing ? (
        <Creator
          board={data}
          workspace={props.workspace}
          paused={props.paused}
          close={() => create(false)}
        />
      ) : (
        <div className="actions">
          <button
            className="primary"
            disabled={props.paused}
            onClick={() => create(true)}
          >
            <Plus />
            {t("New objective")}
          </button>
        </div>
      )}
      {props.focus && !data.objectives.some((g) => g.id === props.focus) && <p>{t("No results")}</p>}
      {data.objectives.filter((g) => !props.focus || props.focus === g.id).map((goal) => (
        <Goal key={goal.id} {...props} goal={goal} today={data.today} />
      ))}
      {!editing && !data.objectives.length && (
        <div className="empty">
          <Target />
          {t("No objectives yet")}
        </div>
      )}
    </div>
  );
}
