import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ArrowUpRight, Plus, Target } from "lucide-react";
import { call, useRead, values, type CommandArgs } from "./api";
import type { ObjectiveBoard, ObjectiveView } from "./generated";
import type { Open } from "./navigation";
import { useStamp, useText } from "./i18n";
import { Alert, Badge } from "./ui";
import "./Objectives.css";

type Props = { workspace: string; open: Open; paused: boolean };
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
  const names = new Map(goal.steps.map((s) => [s.task.id, s.assigned]));
  return (
    <div className="assignments">
      {goal.steps.map(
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
            <input type="number" name="limit" min={1} max={100} required />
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

function Goal({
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
  const latest = new Map(g.observations.map((o) => [o.channel, o]));

  const active = g.status === "active";
  const busy = change.isPending;
  const done = g.steps.filter((s) => s.task.status === "done").length;
  const current = latest.get(channel);
  const args = { id: g.id, fingerprint: g.fingerprint };
  const planner = g.steps.filter((s) => s.planning).at(-1);
  const reports = g.steps.filter(
    (s) =>
      !s.planning && s.task.status === "claimed" && s.task.owner === s.assigned,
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
            {done} / {g.steps.length}
          </b>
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
  const board = useRead(props.workspace, ["objectives", {}], 15000);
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
      {data.objectives.map((goal) => (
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
