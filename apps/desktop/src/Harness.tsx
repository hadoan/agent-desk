import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, useRead, type CommandArgs } from "./api";
import type { ObjectiveView } from "./generated";
import { useStamp, useText } from "./i18n";
import { Alert, Badge } from "./ui";

type Props = { receipt?: string; workspace: string; goal: ObjectiveView; paused: boolean };

export default function Harness(props: Props) {
  const t = useText();
  const [expanded, setExpanded] = useState(!!props.receipt);
  return (
    <details open={expanded} className="task-selection harness" onToggle={(e) => setExpanded(e.currentTarget.open)}>
      <summary>{t("Execution harness")}</summary>
      {expanded && <Panel key={props.goal.id} {...props} />}
    </details>
  );
}

function Panel({ workspace, goal, paused, receipt }: Props) {
  const t = useText();
  const stamp = useStamp();
  const client = useQueryClient();
  const [review, setReview] = useState<CommandArgs<"harness-grant">>();
  const [agent, setAgent] = useState("");
  const query = useRead(workspace, ["harness-status", { objective: goal.id }], 3000);
  const action = useMutation({
    mutationFn: (operation: () => Promise<unknown>) => operation(),
    onSuccess: () => {
      setReview(undefined);
      return client.invalidateQueries({ queryKey: [workspace] });
    },
  });
  const data = query.data;
  if (!data) return <Alert error={query.error} />;
  const busy = action.isPending;
  const locked = busy || paused || data.paused;
  const records = data.executions.filter((e) => !agent || e.agent === agent)
    .sort((a, b) => Number(b.id === receipt) - Number(a.id === receipt));
  const grants = data.grants.filter((g) => !agent || g.agent === agent);
  const canWake = goal.status === "active" && goal.limit - goal.used >= 2 &&
    goal.autonomy?.some((a) => a.enabled && a.state === "idle" && a.remaining > 0);
  return (
    <>
      <div className="actions">
        <select aria-label={t("Filter by agent")} value={agent} onChange={(e) => setAgent(e.target.value)}>
          <option value="">{t("All agents")}</option>
          {[...new Set([...data.grants, ...data.executions].map((r) => r.agent))].map((id) =>
            <option key={id}>{id}</option>)}
        </select>
        {canWake && (
          <button disabled={locked} onClick={() => action.mutate(() => call(workspace, "objective-run", { id: goal.id }))}>
            {t("Run idle agents within budget")}
          </button>
        )}
      </div>
      <Alert error={query.error || action.error} />
      <h4>{t("Tool permissions")} · {grants.length}</h4>
      {grants.map((g) => (
        <article className="selection-row" key={g.id}>
          <div className="actions">
            <strong>{g.agent} · {g.id}</strong>
            <Badge>{g.capability}</Badge>
            <small>{g.active ? t("Uses left") + " · " + g.remaining : t("Inactive")}</small>
            {g.active && <button disabled={busy} onClick={() => action.mutate(() => call(workspace, "harness-revoke", { id: g.id }))}>{t("Revoke")}</button>}
          </div>
          <details>
            <summary>{g.description}</summary>
            {g.complete && <p>{t("Complete task on a passing check")}</p>}
            <pre>{g.recipe}</pre>
          </details>
        </article>
      ))}
      {goal.status === "active" && !!goal.eligible?.length && (
        <details>
          <summary>{t("Authorize a tool")}</summary>
          <p>{t("Applies to future work on this objective. Trusted programs run with your local account permissions. Review the exact tool, destination and limit.")}</p>
          <form className="objective-grid" onChange={() => setReview(undefined)} onSubmit={(event) => {
            event.preventDefault();
            const form = new FormData(event.currentTarget);
            const field = (name: string) => String(form.get(name) ?? "");
            const args = { id: field("id"), agent: field("agent"), objective: goal.id,
              description: field("description"), recipe: field("recipe"), uses: field("uses"),
              complete: String(form.has("complete")), confirm: field("confirm") };
            if (JSON.stringify(review) !== JSON.stringify(args)) { setReview(args); return; }
            action.mutate(() => call(workspace, "harness-grant", args));
          }}>
            <label>{t("Agent")}<select name="agent">{goal.eligible.map((id) => <option key={id}>{id}</option>)}</select></label>
            <label>{t("Tool ID")}<input name="id" required maxLength={48} /></label>
            <label>{t("Purpose")}<input name="description" required maxLength={320} /></label>
            <label>{t("Uses")}<input name="uses" type="number" min={1} required defaultValue="1" /></label>
            <label className="stretch">{t("Tool recipe (JSON)")}<textarea name="recipe" required rows={5} spellCheck={false} /></label>
            <label>{t("Authority")}<select name="confirm">
              <option value="local">{t("Local check or edit")}</option>
              <option value="commit">{t("Exact local commit")}</option>
              <option value="external">{t("External delivery")}</option>
            </select></label>
            <label className="check"><input type="checkbox" name="complete" />{t("Complete task on a passing check")}</label>
            {review && <pre className="stretch">{JSON.stringify(review, null, 2)}</pre>}
            <button disabled={locked}>{review ? t("Confirm tool permission") : t("Review tool permission")}</button>
          </form>
        </details>
      )}
      <h4>{t("Execution evidence")} · {records.length}</h4>
      {!records.length && <small>{t("No tool executions yet.")}</small>}
      {records.map((e) => (
        <article className="selection-row" key={e.id}>
          {e.id === receipt && <strong>{e.id}</strong>}
          <div className="actions">
            <strong>{e.agent} · {e.tool}</strong>
            <Badge>{e.status}</Badge>
            <small>{stamp(e.at)}</small>
            {e.completed && <small>{t("Task completed")}</small>}
            {e.status === "needs_reconciliation" && (
              <button disabled={locked} onClick={() => action.mutate(() => call(workspace, "execution-recover", { id: e.id }))}>{t("Check receipt")}</button>
            )}
          </div>
          <p>{e.hypothesis}</p>
          {e.metric && <p>{e.metric} · {t("Baseline")} {e.baseline || "—"} → {t("Observed")} {e.observed || "—"} · {t("Target")} {e.expected}</p>}
          <small>{e.lesson}</small>
          {e.evidence && ["passed", "failed"].includes(e.status) && (
            <details>
              <summary>{t("Remember this result")}</summary>
              <p>{t("Save the measured lesson and execution reference in workspace memory.")}</p>
              <button disabled={busy} onClick={() => action.mutate(() => call(workspace, "harness-learn", {id:e.id, scope:e.agent, confirm:"remember"}))}>
                {t("Save for this agent")}
              </button>
              <button disabled={busy} onClick={() => action.mutate(() => call(workspace, "harness-learn", {id:e.id, scope:"shared", confirm:"remember"}))}>
                {t("Share with workspace")}
              </button>
            </details>
          )}
          <details><summary>{t("Evidence")}</summary><pre>{[e.id,e.task,e.run,e.evidence].join("\n")}</pre></details>
        </article>
      ))}
    </>
  );
}
