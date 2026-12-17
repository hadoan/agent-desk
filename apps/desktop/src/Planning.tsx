import { useState, useContext } from "react";
import { ArrowDown, Plus, Trash2 } from "lucide-react";
import { values, type Flow, type Post, type Save, type Snapshot } from "./api";
import { Badge, Field, Json } from "./ui";
import { useStamp, useText, Locale } from "./i18n";
import { Submit, lineChanges } from "./Editor";
import { DeliveryMetrics, MetricFields } from "./Pilot";
import { Pagination } from "./Pagination";

// Only known workflow diagnostics can be translated. Older records can
// contain free-form text that coincides with an unrelated UI label.
const blockReasons: Record<string, [string, string]> = {
  "invalid evidence rule or automated human gate": [
    "Ungültige Nachweisregel. Eine menschliche Prüfung darf nicht automatisiert werden.",
    "Quy tắc bằng chứng không hợp lệ. Không được tự động hóa bước xét duyệt của con người.",
  ],
  "unavailable actor or gate requires verified owner": [
    "Die zuständige Person oder der Agent ist nicht verfügbar oder die Prüfung erfordert einen verifizierten Inhaber.",
    "Người hoặc tác nhân phụ trách không khả dụng hoặc bước xét duyệt yêu cầu chủ sở hữu đã xác minh.",
  ],
  "workflow permission denied": [
    "Die Berechtigung für diesen Arbeitsablauf fehlt.",
    "Không có quyền thực hiện quy trình này.",
  ],
  "claim the bound task with the selected actor": [
    "Lassen Sie die ausgewählte Person oder den Agenten die verknüpfte Aufgabe übernehmen.",
    "Hãy để người hoặc tác nhân đã chọn nhận nhiệm vụ liên kết.",
  ],
  "missing, expired or invalidated run approval": [
    "Die Freigabe für den Lauf fehlt, ist abgelaufen oder wurde ungültig.",
    "Phê duyệt cho lần chạy bị thiếu, đã hết hạn hoặc không còn hiệu lực.",
  ],
  "workflow evidence changed, cancel and recreate": [
    "Die Nachweise haben sich geändert. Brechen Sie den Arbeitsablauf ab und erstellen Sie ihn neu.",
    "Bằng chứng đã thay đổi. Hãy hủy và tạo lại quy trình.",
  ],
};

const workflowText: Record<string, [string, string]> = {
  "Edit a copy": ["Kopie bearbeiten", "Chỉnh sửa bản sao"],
  "Discard copy": ["Kopie verwerfen", "Hủy bản sao"],
  "Create workflow": ["Arbeitsablauf erstellen", "Tạo quy trình"],
  "This draft is inactive. Edit a copy to choose local tasks and runs. The original draft stays available for reuse.":
    [
      "Dieser Entwurf ist inaktiv. Bearbeiten Sie eine Kopie, um lokale Aufgaben und Läufe auszuwählen. Der ursprüngliche Entwurf bleibt für die Wiederverwendung verfügbar.",
      "Bản nháp này chưa hoạt động. Chỉnh sửa bản sao để chọn nhiệm vụ và lần chạy tại đây. Bản nháp gốc vẫn có thể dùng lại.",
    ],
  "Review the names and choose new evidence sources. Creating this workflow can immediately complete steps whose conditions are already met.":
    [
      "Prüfen Sie die Namen und wählen Sie neue Nachweisquellen. Beim Erstellen können Schritte sofort abgeschlossen werden, wenn ihre Bedingungen bereits erfüllt sind.",
      "Kiểm tra tên và chọn nguồn bằng chứng mới. Khi tạo quy trình này, những bước đã đủ điều kiện có thể hoàn thành ngay.",
    ],
  "Resume the workspace before creating a workflow.": [
    "Setzen Sie den Arbeitsbereich fort, bevor Sie einen Arbeitsablauf erstellen.",
    "Tiếp tục hoạt động của không gian làm việc trước khi tạo quy trình.",
  ],
  "Check the name, step titles, active agents and required evidence sources.": [
    "Prüfen Sie den Namen, die Schritttitel, die aktiven Agenten und die erforderlichen Nachweisquellen.",
    "Kiểm tra tên, tiêu đề từng bước, tác nhân đang hoạt động và nguồn bằng chứng bắt buộc.",
  ],
  "Completion rule": ["Abschlussregel", "Quy tắc hoàn thành"],
  manual: ["Manueller Nachweis", "Bằng chứng thủ công"],
  task_done: ["Aufgabe abgeschlossen", "Nhiệm vụ đã hoàn thành"],
  approved_run: ["Geprüfter Entwurf", "Bản nháp được phê duyệt"],
  collect: ["Nachweise zusammenführen", "Tổng hợp bằng chứng"],
  "Manual evidence": ["Manueller Nachweis", "Bằng chứng thủ công"],
  "Task completed": ["Aufgabe abgeschlossen", "Nhiệm vụ đã hoàn thành"],
  "Draft approved": ["Entwurf genehmigt", "Bản nháp được phê duyệt"],
  "Collect evidence": ["Nachweise zusammenführen", "Tổng hợp bằng chứng"],
  "Existing evidence only. No agent starts automatically.": [
    "Nur vorhandene Nachweise. Kein Agent startet automatisch.",
    "Chỉ dùng bằng chứng hiện có. Không tự động chạy tác nhân.",
  ],
  "Awaiting local evidence": [
    "Wartet auf lokalen Nachweis",
    "Đang chờ bằng chứng cục bộ",
  ],
  "Compare evidence": ["Nachweise vergleichen", "So sánh bằng chứng"],
  "First source": ["Erste Quelle", "Nguồn thứ nhất"],
  "Second source": ["Zweite Quelle", "Nguồn thứ hai"],
  "Evidence source": ["Nachweisquelle", "Nguồn bằng chứng"],
  "Source changed or inaccessible. Check the original evidence before continuing.":
    [
      "Quelle geändert oder nicht verfügbar. Prüfen Sie zuerst die ursprünglichen Nachweise.",
      "Nguồn đã thay đổi hoặc không truy cập được. Hãy kiểm tra bằng chứng gốc trước khi tiếp tục.",
    ],
  "Recorded by": ["Erfasst von", "Ghi nhận bởi"],
  "local-rule": ["Lokale Regel", "Quy tắc cục bộ"],
};
function useWorkflowText() {
  const lang = useContext(Locale);
  const fallback = useText();
  return (key: string) =>
    lang === "en"
      ? fallback(key)
      : (workflowText[key]?.[lang === "de" ? 0 : 1] ?? fallback(key));
}
const modes = {
  manual: "Manual evidence",
  task_done: "Task completed",
  approved_run: "Draft approved",
  collect: "Collect evidence",
};
type Rule = keyof typeof modes;
type SourceStep = Flow["steps"][number];
const step = (
  id: string,
  after: string[],
): Pick<
  SourceStep,
  | "id"
  | "title"
  | "actor"
  | "after"
  | "gate"
  | "when"
  | "automation"
  | "task"
  | "run"
> => ({
  id,
  title: "",
  actor: "owner",
  after,
  gate: false,
  when: "success",
  automation: "manual" as Rule,
  task: "",
  run: "",
});
type GraphNode = Pick<
  SourceStep,
  "id" | "gate" | "actor" | "after" | "when" | "title" | "automation"
> & { status?: string };

// Only copy graph definitions. Earlier bindings, evidence and runtime state
// must never become inputs to a newly created workflow.
function copySteps(flow: Flow) {
  return flow.steps.map(
    ({ id, after, title, actor, gate, when, automation }) => ({
      ...step(id, [...after]),
      title,
      actor,
      gate,
      when,
      automation,
    }),
  );
}

function eligibleTask(task: Snapshot["tasks"][number], actor: string) {
  return task.owner === actor && ["claimed", "done"].includes(task.status);
}

function eligibleRun(
  run: Snapshot["runs"][number],
  actor: string,
  task: string,
) {
  return (
    run.task === task &&
    run.agent === actor &&
    run.status === "succeeded" &&
    !!run.fingerprint &&
    (run.decision === "delivered" ||
      (["pending", "approved"].includes(run.decision) &&
        run.expires * 1000 > Date.now()))
  );
}

function Graph({ nodes }: { nodes: GraphNode[] }) {
  const t = useWorkflowText();
  // Both the builder and the engine keep parents before children.
  const levels = new Map<string, number>();
  const rows: GraphNode[][] = [];
  for (const node of nodes) {
    const level = Math.max(
      0,
      ...node.after.map((parent) => (levels.get(parent) ?? 0) + 1),
    );
    levels.set(node.id, level);
    (rows[level] ??= []).push(node);
  }
  return (
    <section className="graph" aria-label={t("Workflow map")}>
      {rows.map((row, i) => (
        <div key={i}>
          {i > 0 && <ArrowDown aria-hidden />}
          <div className="lane">
            {row.map((n) => (
              <button
                type="button"
                className={n.gate ? "gate" : ""}
                key={n.id}
                onClick={() => document.getElementById("step-" + n.id)?.focus()}
              >
                <strong>
                  {n.id} · {n.title || n.actor}
                </strong>
                <small>{n.gate ? t("Human review") : n.actor}</small>
                {n.automation && n.automation !== "manual" && (
                  <small>{t(modes[n.automation])}</small>
                )}
                {n.after.length > 0 && (
                  <small>
                    {t("After")} {n.after.join(" + ")} · {t(n.when)}
                  </small>
                )}
                {n.status && <Badge>{n.status}</Badge>}
              </button>
            ))}
          </div>
        </div>
      ))}
    </section>
  );
}
function CompareEvidence({ steps }: { steps: SourceStep[] }) {
  const t = useWorkflowText();
  const options = steps.filter((s) => s.evidence);
  const [first, selectFirst] = useState("");
  const [second, selectSecond] = useState("");
  if (options.length < 2) return null;
  const left = options.find((n) => n.id === first) ?? options[0];
  const right =
    options.find((n) => n.id === second && n.id !== left.id) ??
    options.find((n) => n.id !== left.id)!;
  return (
    <details>
      <summary>{t("Compare evidence")}</summary>
      <div className="fields">
        <label>
          {t("First source")}
          <select value={left.id} onChange={(e) => selectFirst(e.target.value)}>
            {options.map((n) => (
              <option key={n.id} value={n.id}>
                {n.id} · {n.title}
              </option>
            ))}
          </select>
        </label>
        <label>
          {t("Second source")}
          <select
            value={right.id}
            onChange={(e) => selectSecond(e.target.value)}
          >
            {options
              .filter((n) => n.id !== left.id)
              .map((n) => (
                <option key={n.id} value={n.id}>
                  {n.id} · {n.title}
                </option>
              ))}
          </select>
        </label>
      </div>
      <Json value={lineChanges(left.evidence, right.evidence)} />
    </details>
  );
}
export function Workflow({
  record: f,
  s,
  save,
}: {
  record?: Flow;
  s: Snapshot;
  save: Save;
}) {
  const stamp = useStamp();
  const t = useWorkflowText();
  const language = useContext(Locale);
  const [steps, set] = useState([step("s1", [])]);
  const [copy, edit] = useState<string>();
  const [invalid, warn] = useState(false);
  const draft = f?.status === "draft";
  const source = draft
    ? JSON.stringify([s.board.workspace, f.id, f.revision])
    : undefined;
  const active = s.agents.filter((agent) => agent.status === "active");
  function update(i: number, patch: Partial<ReturnType<typeof step>>) {
    set(
      steps.map((x, j) =>
        i === j
          ? {
              ...x,
              ...patch,
              ...(patch.after?.length === 0
                ? {
                    when: "success",
                    ...(x.automation === "collect"
                      ? { automation: "manual" as Rule }
                      : {}),
                  }
                : {}),
            }
          : x,
      ),
    );
  }
  if (!f || (draft && copy === source))
    return (
      <form
        key={source}
        onChange={() => warn(false)}
        onSubmit={(e) => {
          e.preventDefault();
          if (s.paused || !e.currentTarget.checkValidity()) return;
          const { name } = values(e.currentTarget)("name");
          const bytes = new TextEncoder();
          if (
            !name.trim() ||
            bytes.encode(name).length > 180 ||
            steps.some(
              (item) =>
                !item.title.trim() ||
                bytes.encode(item.title).length > 360 ||
                (item.actor !== "owner" &&
                  !active.some((a) => a.id === item.actor)) ||
                ((item.automation === "task_done" ||
                  item.automation === "approved_run") &&
                  !s.tasks.some(
                    (task) =>
                      task.id === item.task && eligibleTask(task, item.actor),
                  )) ||
                (item.automation === "approved_run" &&
                  !s.runs.some(
                    (run) =>
                      run.id === item.run &&
                      eligibleRun(run, item.actor, item.task),
                  )),
            )
          ) {
            warn(true);
            return;
          }
          void save("flow_create", {
            name,
            steps: JSON.stringify(steps),
          });
        }}
      >
        {draft && (
          <p>
            {t(
              "Review the names and choose new evidence sources. Creating this workflow can immediately complete steps whose conditions are already met.",
            )}
          </p>
        )}
        <Field name="name" label="Name" value={f?.name} required />
        <p>
          {t(
            "Select earlier steps to wait for them. Clear all dependencies to start in parallel.",
          )}
        </p>
        <Graph nodes={steps} />
        <small>
          {t("Existing evidence only. No agent starts automatically.")}
        </small>
        {steps.map((a, i) => (
          <div
            className="node"
            key={a.id}
            id={"step-" + a.id}
            role="group"
            aria-label={a.id}
            tabIndex={-1}
          >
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
                disabled={a.gate || a.automation === "collect"}
                required
                value={
                  active.some((agent) => agent.id === a.actor) ? a.actor : ""
                }
                onChange={(e) =>
                  update(i, { actor: e.target.value, task: "", run: "" })
                }
              >
                <option value="">—</option>
                {active.map((x) => (
                  <option key={x.id}>{x.id}</option>
                ))}
              </select>
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={a.gate}
                onChange={(e) =>
                  update(i, {
                    gate: e.target.checked,
                    actor: "owner",
                    automation: "manual",
                    task: "",
                    run: "",
                  })
                }
              />
              {t("Human review")}
            </label>
            {!a.gate && (
              <label>
                {t("Completion rule")}
                <select
                  value={a.automation}
                  onChange={(e) => {
                    const automation = e.target.value as Rule;
                    update(i, {
                      automation,
                      actor: automation === "collect" ? "owner" : a.actor,
                      when: "success",
                      task: "",
                      run: "",
                    });
                  }}
                >
                  {Object.entries(modes)
                    .filter(
                      ([mode]) => mode !== "collect" || a.after.length > 0,
                    )
                    .map(([mode, label]) => (
                      <option key={mode} value={mode}>
                        {t(label)}
                      </option>
                    ))}
                </select>
              </label>
            )}
            {(a.automation === "approved_run" ||
              a.automation === "task_done") && (
              <label>
                {t("Task")}
                <select
                  required
                  value={a.task}
                  onChange={(e) => update(i, { task: e.target.value, run: "" })}
                >
                  <option value="">—</option>
                  {s.tasks
                    .filter((task) => eligibleTask(task, a.actor))
                    .map((task) => (
                      <option key={task.id} value={task.id}>
                        {task.id} · {task.title}
                      </option>
                    ))}
                </select>
              </label>
            )}
            {a.automation === "approved_run" && (
              <label>
                {t("Evidence source")}
                <select
                  required
                  value={a.run}
                  onChange={(e) => update(i, { run: e.target.value })}
                >
                  <option value="">—</option>
                  {s.runs
                    .filter((run) => eligibleRun(run, a.actor, a.task))
                    .map((run) => (
                      <option key={run.id} value={run.id}>
                        {run.id} · {run.destination} · {t(run.decision)}
                      </option>
                    ))}
                </select>
              </label>
            )}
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
                {!!a.after.length && a.automation === "manual" && (
                  <select
                    aria-label={t("Condition")}
                    value={a.when}
                    onChange={(e) => {
                      const when = e.target.value;
                      if (
                        when === "success" ||
                        when === "rejected" ||
                        when === "always"
                      )
                        update(i, { when });
                    }}
                  >
                    {["success", "rejected", "always"].map((w) => (
                      <option key={w} value={w}>
                        {t(w)}
                      </option>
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
        {invalid && (
          <p role="alert">
            {t(
              "Check the name, step titles, active agents and required evidence sources.",
            )}
          </p>
        )}
        {s.paused && (
          <p>{t("Resume the workspace before creating a workflow.")}</p>
        )}
        <div className="actions">
          <button
            type="button"
            disabled={steps.length >= 64}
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
          {draft && (
            <button type="button" onClick={() => edit(undefined)}>
              {t("Discard copy")}
            </button>
          )}
          <button type="submit" disabled={s.paused} className="primary">
            {t(draft ? "Create workflow" : "Save")}
          </button>
        </div>
      </form>
    );
  const { blocked } = f;
  const canAdvance = f.status === "active" && !blocked && !s.paused;
  return (
    <>
      <h3>
        {f.name} · v{f.revision} <Badge>{f.status}</Badge>
      </h3>
      <Graph nodes={f.steps} />
      {draft && (
        <>
          <p>
            {t(
              "This draft is inactive. Edit a copy to choose local tasks and runs. The original draft stays available for reuse.",
            )}
          </p>
          <button
            type="button"
            className="primary"
            onClick={() => {
              set(copySteps(f));
              warn(false);
              edit(source);
            }}
          >
            {t("Edit a copy")}
          </button>
        </>
      )}
      {blocked && (
        <p className="warn" role="alert">
          {t(
            "Source changed or inaccessible. Check the original evidence before continuing.",
          )}{" "}
          {language !== "en" && Object.hasOwn(blockReasons, blocked)
            ? blockReasons[blocked][language === "de" ? 0 : 1]
            : blocked}
        </p>
      )}
      <CompareEvidence steps={f.steps} />
      {f.steps.map((a: SourceStep) => (
        <div
          key={a.id}
          className="node"
          id={"step-" + a.id}
          role="group"
          aria-label={a.title}
          tabIndex={-1}
        >
          {a.after.length > 0 && (
            <small>
              <ArrowDown />
              {a.after.join(" + ")} · {t(a.when)}
            </small>
          )}
          <strong>
            {a.id} · {a.title} · {a.actor} <Badge>{a.status}</Badge>
          </strong>
          {a.automation && a.automation !== "manual" && (
            <>
              <p>
                {t(modes[a.automation])} · {a.task} {a.run}
              </p>
              {a.source_digest && <small>{a.source_digest}</small>}
              {a.status === "ready" && canAdvance && (
                <p>{t("Awaiting local evidence")}</p>
              )}
            </>
          )}
          {a.evidence && <Json value={a.evidence} />}
          {a.recorded_by && (
            <small>
              {t("Recorded by")} ·{" "}
              {["owner", "local-rule"].includes(a.recorded_by)
                ? t(a.recorded_by)
                : a.recorded_by}{" "}
              {a.updated ? stamp(a.updated) : ""}
            </small>
          )}
          {!!a.failures?.length && (
            <details>
              <summary>
                {t("Retry history")} · {a.failures.length}
              </summary>
              {a.failures.map((entry, i) => (
                <Json key={i} value={entry} />
              ))}
            </details>
          )}
          {a.status === "ready" &&
            canAdvance &&
            (!a.automation || a.automation === "manual") && (
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  const button = (e.nativeEvent as SubmitEvent).submitter;
                  if (!(button instanceof HTMLButtonElement)) return;
                  void save("flow_advance", {
                    id: f.id,
                    step: a.id,
                    evidence: values(e.currentTarget)("evidence").evidence,
                    decision: button.value,
                    revision: String(f.revision),
                  });
                }}
              >
                <Field name="evidence" label="Evidence" required />
                <div className="actions">
                  <button
                    className="primary"
                    value={a.gate ? "approve" : "done"}
                  >
                    {t(a.gate ? "Approve" : "Done")}
                  </button>
                  {!a.gate && (a.failures?.length ?? 0) < 2 && (
                    <button value="retry">{t("Retry")}</button>
                  )}
                  <button value="reject">{t("Reject")}</button>
                </div>
              </form>
            )}
        </div>
      ))}
      {f.status === "active" && (
        <Submit
          command={() => [
            "flow_cancel",
            { id: f.id, revision: String(f.revision) },
          ]}
          save={save}
          label="Cancel"
          confirm
        />
      )}
    </>
  );
}
function RevisionDiff({
  before,
  current,
}: {
  before: Post["revisions"][number];
  current: Post;
}) {
  const t = useText();
  const [expanded, setExpanded] = useState(false);
  return (
    <details onToggle={(e) => setExpanded(e.currentTarget.open)}>
      <summary>
        v{before.revision} → v{current.revision}
      </summary>
      {expanded && (
        <>
          <p>{t("Destination")}</p>
          <Json value={lineChanges(before.destination, current.destination)} />
          <p>{t("Live confirmation")}</p>
          <Json value={lineChanges(before.live, current.live)} />
          <p>{t("Copy")}</p>
          <Json value={lineChanges(before.copy, current.copy)} />
        </>
      )}
    </details>
  );
}

export function Publication({
  record: p,
  save,
}: {
  record?: Post;
  save: Save;
}) {
  const stamp = useStamp();
  const t = useText();
  if (!p)
    return (
      <Submit
        command={(pick) => [
          "post_create",
          pick("title", "destination", "evidence", "copy"),
        ]}
        save={save}
      >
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
          {t(p.expires * 1000 > Date.now() ? "Expires" : "Expired")} ·{" "}
          {stamp(p.expires)} · {fingerprint}
        </small>
      )}
      <p>
        {t("Manual delivery only")} · {t("Cost unknown")}
      </p>
      {p.team && (
        <section>
          <p className="warn">
            {t("Team review is read only on this device.")}
          </p>
          <p>
            {t("Submitted by")} · {p.team.submitted_by}
          </p>
          <p>
            {t("Confirmed by")} · {p.team.confirmed_by || "—"}
          </p>
          <p>
            {t("Edited by")} · {p.team.edited_by || "—"}
          </p>
          <p>
            {t("Recorded by")} · {p.team.recorded_by || "—"}
          </p>
          {p.team.withdrawn && <Badge>withdrawn</Badge>}
        </section>
      )}
      {!!p.revisions?.length && (
        <details>
          <summary>{t("Compare revisions")}</summary>
          <Pagination
            key={id}
            total={p.revisions.length}
            label={t("Compare revisions")}
          >
            {(start, end) =>
              p.revisions
                .slice(p.revisions.length - end, p.revisions.length - start)
                .reverse()
                .map((v) => (
                  <RevisionDiff key={v.revision} before={v} current={p} />
                ))
            }
          </Pagination>
        </details>
      )}
      {!p.team && p.status !== "delivered" && (
        <>
          <details>
            <summary>{t("Edit")}</summary>
            <p>{t("Saving edits requires a new review.")}</p>
            <Submit
              command={(pick) => [
                "post_edit",
                { id, fingerprint, ...pick("copy", "destination") },
              ]}
              save={save}
            >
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
              command={(pick) => ["post_confirm", { id, ...pick("live") }]}
              save={save}
              label="Confirm"
            >
              <Field name="live" label="Live confirmation" required />
            </Submit>
          </details>
        </>
      )}
      {!p.team && p.status === "pending" && p.expires * 1000 > Date.now() && (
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
      {!p.team && p.status === "approved" && p.expires * 1000 > Date.now() && (
        <Submit
          command={(pick) => [
            "post_receipt",
            {
              id,
              fingerprint,
              ...pick(
                "receipt",
                "prepared_minutes",
                "review_minutes",
                "corrections",
                "qualified",
              ),
            },
          ]}
          save={save}
          label="Record receipt"
        >
          <Field name="receipt" label="Receipt" required />
          <MetricFields />
        </Submit>
      )}
      {p.receipt && (
        <>
          <p>
            {t("Receipt")} · {p.receipt}
          </p>
          <DeliveryMetrics record={p} save={save} />
        </>
      )}
      <details>
        <summary>{t("History")}</summary>
        {p.history.length ? (
          <Pagination key={id} total={p.history.length} label={t("History")}>
            {(start, end) =>
              p.history.slice(start, end).map((d, i) => (
                <div className="block" key={start + i}>
                  <Badge>{d.status}</Badge> v{d.revision} · {d.actor} ·{" "}
                  {stamp(d.at)}
                  <small>{d.fingerprint}</small>
                </div>
              ))
            }
          </Pagination>
        ) : (
          <p>{t("No entries yet")}</p>
        )}
      </details>
    </>
  );
}
