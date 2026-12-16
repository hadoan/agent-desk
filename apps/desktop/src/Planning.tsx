import { useState } from "react";
import { ArrowDown, Plus, Trash2 } from "lucide-react";
import {
  stamp,
  values,
  type Flow,
  type Post,
  type Save,
  type Snapshot,
} from "./api";
import { Badge, Field, Json } from "./ui";
import { useText } from "./i18n";
import { Submit } from "./Editor";

const step = (id: string, after: string[]) => ({
  id,
  title: "",
  actor: "owner",
  after,
  gate: false,
  when: "success",
});
export function Workflow({
  record: f,
  s,
  save,
}: {
  record?: Flow;
  s: Snapshot;
  save: Save;
}) {
  const t = useText();
  const [steps, set] = useState([step("s1", [])]);
  function update(i: number, patch: Partial<ReturnType<typeof step>>) {
    set(steps.map((x, j) => (i === j ? { ...x, ...patch } : x)));
  }
  if (!f)
    return (
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void save("flow_create", {
            ...values(e.currentTarget),
            steps: JSON.stringify(steps),
          });
        }}
      >
        <Field name="name" label="Name" required />
        {steps.map((a, i) => (
          <div className="node" key={a.id}>
            <strong>{a.id}</strong>
            <label>
              {t("Title")}
              <input
                value={a.title}
                required
                onChange={(e) => update(i, { title: e.target.value })}
              />
            </label>
            <label>
              {t("Agent")}
              <select
                disabled={a.gate}
                value={a.actor}
                onChange={(e) => update(i, { actor: e.target.value })}
              >
                {s.agents
                  .filter((x) => x.status === "active")
                  .map((x) => (
                    <option key={x.id}>{x.id}</option>
                  ))}
              </select>
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={a.gate}
                onChange={(e) =>
                  update(i, { gate: e.target.checked, actor: "owner" })
                }
              />
              {t("Human review")}
            </label>
            {i > 0 && (
              <div className="actions">
                {t("After")}
                {steps.slice(0, i).map((x) => (
                  <label key={x.id} className="check">
                    <input
                      type="checkbox"
                      checked={a.after.includes(x.id)}
                      onChange={(e) =>
                        update(i, {
                          after: e.target.checked
                            ? [...a.after, x.id]
                            : a.after.filter((id) => id !== x.id),
                        })
                      }
                    />
                    {x.id}
                  </label>
                ))}
                {!!a.after.length && (
                  <select
                    aria-label={t("Condition")}
                    value={a.when}
                    onChange={(e) => update(i, { when: e.target.value })}
                  >
                    {["success", "rejected", "always"].map((w) => (
                      <option key={w}>{w}</option>
                    ))}
                  </select>
                )}
                {i === steps.length - 1 && (
                  <button
                    type="button"
                    aria-label={t("Remove")}
                    onClick={() => set(steps.slice(0, -1))}
                  >
                    <Trash2 />
                  </button>
                )}
              </div>
            )}
          </div>
        ))}
        <div className="actions">
          <button
            type="button"
            onClick={() =>
              set([
                ...steps,
                step("s" + (steps.length + 1), [steps.at(-1)!.id]),
              ])
            }
          >
            <Plus />
            {t("Add step")}
          </button>
          <button className="primary">{t("Save")}</button>
        </div>
      </form>
    );
  return (
    <>
      <h3>
        {f.name} · v{f.revision} <Badge>{f.status}</Badge>
      </h3>
      {f.steps.map((a) => (
        <div key={a.id} className="node">
          {a.after.length > 0 && (
            <small>
              <ArrowDown />
              {a.after.join(" + ")} · {a.when}
            </small>
          )}
          <strong>
            {a.id} · {a.title} · {a.actor} <Badge>{a.status}</Badge>
          </strong>
          {a.evidence && <Json value={a.evidence} />}
          {a.status === "ready" && f.status === "active" && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const button = (e.nativeEvent as SubmitEvent)
                  .submitter as HTMLButtonElement;
                void save("flow_advance", {
                  id: f.id,
                  step: a.id,
                  evidence: values(e.currentTarget).evidence,
                  decision: button.value,
                  revision: String(f.revision),
                });
              }}
            >
              <Field name="evidence" label="Evidence" required />
              <div className="actions">
                <button className="primary" value={a.gate ? "approve" : "done"}>
                  {t(a.gate ? "Approve" : "Done")}
                </button>
                <button value={a.gate ? "reject" : "retry"}>
                  {t(a.gate ? "Reject" : "Retry")}
                </button>
              </div>
            </form>
          )}
        </div>
      ))}
      {f.status === "active" && (
        <Submit
          action="flow_cancel"
          save={save}
          label="Cancel"
          extra={{ id: f.id, revision: String(f.revision) }}
          confirm
        />
      )}
    </>
  );
}
export function Publication({
  record: p,
  save,
}: {
  record?: Post;
  save: Save;
}) {
  const t = useText();
  if (!p)
    return (
      <Submit action="post_create" save={save}>
        <Field name="title" label="Title" required />
        <Field name="destination" label="Destination" required />
        <Field name="evidence" label="Evidence" required />
        <Field name="copy" label="Copy" kind="area" required />
      </Submit>
    );
  const { id, fingerprint } = p;
  return (
    <>
      <h3>
        {p.title} · v{p.revision} <Badge>{p.status}</Badge>
      </h3>
      <p>
        {t("Evidence")} · {p.evidence}
      </p>
      <p>
        {t("Live confirmation")} · {p.live || "—"}
      </p>
      <p>
        {t("Destination")} · {p.destination}
      </p>
      <Json value={p.copy} />
      {p.expires > 0 && (
        <small>
          {stamp(p.expires)} · {fingerprint}
        </small>
      )}
      {p.status !== "delivered" && (
        <>
          <details>
            <summary>{t("Edit")}</summary>
            <Submit action="post_edit" save={save} extra={{ id, fingerprint }}>
              <Field
                name="copy"
                label="Copy"
                kind="area"
                value={p.copy}
                required
              />
              <Field
                name="destination"
                label="Destination"
                value={p.destination}
                required
              />
            </Submit>
          </details>
          <details open={!p.live}>
            <summary>{t("Live confirmation")}</summary>
            <Submit
              action="post_confirm"
              save={save}
              extra={{ id }}
              label="Confirm"
            >
              <Field name="live" label="Live confirmation" required />
            </Submit>
          </details>
        </>
      )}
      {p.status === "pending" && (
        <div className="actions">
          {[
            ["approve", "Approve"],
            ["reject", "Reject"],
            ["changes", "Request changes"],
          ].map(([decision, label]) => (
            <button
              key={decision}
              className={decision === "approve" ? "primary" : ""}
              onClick={() => save("post_decide", { id, fingerprint, decision })}
            >
              {t(label)}
            </button>
          ))}
        </div>
      )}
      {p.status === "approved" && (
        <Submit
          action="post_receipt"
          save={save}
          extra={{ id, fingerprint }}
          label="Record receipt"
        >
          <Field name="receipt" label="Receipt" required />
          <Field name="qualified" label="Qualified responses" kind="number" />
          <Field
            name="prepared_minutes"
            label="Preparation (min)"
            kind="number"
          />
          <Field name="review_minutes" label="Review (min)" kind="number" />
          <Field name="corrections" label="Corrections" kind="number" />
        </Submit>
      )}
      {p.receipt && (
        <p>
          {p.receipt} · {t("Qualified responses")} {p.qualified ?? t("Unknown")}
        </p>
      )}
      <details>
        <summary>{t("History")}</summary>
        <Json value={p.history} />
      </details>
    </>
  );
}
