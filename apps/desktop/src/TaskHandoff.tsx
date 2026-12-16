import { useContext, useState } from "react";
import { values, type Save, type Snapshot } from "./api";
import type { Message, Task } from "./generated";
import { Locale, useText } from "./i18n";
import { Field, Json } from "./ui";

const words: Record<string, [string, string]> = {
  Sender: ["Absender", "Người gửi"],
  Recipient: ["Empfänger", "Người nhận"],
  bytes: ["Byte", "byte"],
  "Proposed action": ["Vorgeschlagene Aktion", "Hành động đề xuất"],
  "Evidence references": ["Nachweisverweise", "Tham chiếu bằng chứng"],
  "Override acceptance criteria": [
    "Abnahmekriterien überschreiben",
    "Thay thế điều kiện nghiệm thu",
  ],
  "Leave blank to use the task criteria.": [
    "Leer lassen, um die Kriterien der Aufgabe zu verwenden.",
    "Để trống để dùng điều kiện nghiệm thu của nhiệm vụ.",
  ],
  "Message details": ["Nachrichtendetails", "Chi tiết tin nhắn"],
  "Correlation ID": ["Korrelations-ID", "Mã liên kết"],
  "Previous message": ["Vorherige Nachricht", "Tin nhắn trước"],
  "Task when the draft was started": [
    "Aufgabe zu Beginn des Entwurfs",
    "Nhiệm vụ khi bắt đầu bản nháp",
  ],
  "Chain depth": ["Übergabestufe", "Độ sâu chuỗi bàn giao"],
  "Continue this handoff chain": [
    "Diese Übergabekette fortsetzen",
    "Tiếp tục chuỗi bàn giao này",
  ],
  "This chain reached its limit. Start a new chain if needed.": [
    "Diese Kette hat ihr Limit erreicht. Bei Bedarf eine neue Kette beginnen.",
    "Chuỗi này đã đạt giới hạn. Hãy bắt đầu chuỗi mới nếu cần.",
  ],
  "The task has reached its handoff limit.": [
    "Das Übergabelimit dieser Aufgabe ist erreicht.",
    "Nhiệm vụ đã đạt giới hạn số lần bàn giao.",
  ],
  "The task is complete. This draft cannot be sent.": [
    "Die Aufgabe ist erledigt. Dieser Entwurf kann nicht gesendet werden.",
    "Nhiệm vụ đã hoàn thành. Không thể gửi bản nháp này.",
  ],
  "The task or previous handoff changed. Review the current task before sending.":
    [
      "Die Aufgabe oder die vorherige Übergabe hat sich geändert. Prüfen Sie vor dem Senden die aktuelle Aufgabe.",
      "Nhiệm vụ hoặc lần bàn giao trước đã thay đổi. Hãy kiểm tra nhiệm vụ hiện tại trước khi gửi.",
    ],
  "Use current task and clear chain selection": [
    "Aktuelle Aufgabe verwenden und Kettenauswahl aufheben",
    "Dùng nhiệm vụ hiện tại và bỏ chọn chuỗi",
  ],
  "UTF-8 byte limit exceeded": [
    "UTF-8-Bytegrenze überschritten",
    "Vượt giới hạn byte UTF-8",
  ],
};

function useHandoffText() {
  const language = useContext(Locale);
  const common = useText();
  return (key: string) =>
    language === "en"
      ? key
      : (words[key]?.[language === "de" ? 0 : 1] ?? common(key));
}

export function HandoffRecord({ message: m }: { message: Message }) {
  const t = useHandoffText();
  const [expanded, show] = useState(false);
  return (
    <>
      <strong>
        {m.task} → {m.agent}
      </strong>
      {m.due && (
        <>
          {" "}
          · {t("Due")} {m.due}
        </>
      )}
      {m.sender && (
        <>
          {" "}
          · {t("Sender")} · {m.sender}
        </>
      )}
      <p style={{ whiteSpace: "pre-wrap" }}>{m.text}</p>
      <details onToggle={(event) => show(event.currentTarget.open)}>
        <summary>{t("Message details")}</summary>
        {expanded && (
          <>
            <dl className="facts">
              <dt>{t("ID")}</dt>
              <dd>{m.id}</dd>
              {m.correlation && (
                <>
                  <dt>{t("Correlation ID")}</dt>
                  <dd>{m.correlation}</dd>
                </>
              )}
              {m.parent && (
                <>
                  <dt>{t("Previous message")}</dt>
                  <dd>{m.parent}</dd>
                </>
              )}
              {m.depth !== undefined && (
                <>
                  <dt>{t("Chain depth")}</dt>
                  <dd>{m.depth}</dd>
                </>
              )}
            </dl>
            {m.evidence && (
              <>
                <strong>{t("Evidence references")}</strong>
                <Json value={m.evidence} />
              </>
            )}
            {m.criteria && (
              <>
                <strong>{t("Acceptance criteria")}</strong>
                <Json value={m.criteria} />
              </>
            )}
          </>
        )}
      </details>
    </>
  );
}

type Props = { task: Task; s: Snapshot; save: Save };

export function TaskHandoff(props: Props) {
  const t = useHandoffText();
  // Capture the source when the user starts a draft, not on initial page
  // load. Collapsing the section or receiving a refresh must not reset it.
  const [started, start] = useState(false);
  if (!started && props.task.status === "done") return null;
  return (
    <details
      onToggle={(event) => {
        if (event.currentTarget.open) start(true);
      }}
    >
      <summary>{t("Hand off")}</summary>
      {started && <Draft {...props} />}
    </details>
  );
}

function Draft({ task, s, save }: Props) {
  const t = useHandoffText();
  const [source, review] = useState(task);
  const [parent, continueFrom] = useState<Message>();
  const [evidence, setEvidence] = useState("");
  const [criteria, setCriteria] = useState("");
  const encoder = new TextEncoder();
  const evidenceSize = encoder.encode(evidence.trim()).length;
  const criteriaSize = encoder.encode(
    criteria.trim() ? criteria : source.criteria,
  ).length;
  const overflow = evidenceSize > 2048 || criteriaSize > 4096;
  // The task view supplies creation order, including acknowledged records.
  const messages = s.messages.filter((m) => m.task === task.id);
  const latest = messages.at(-1);
  const prior =
    task.status === "claimed" &&
    latest?.agent === task.owner &&
    latest.correlation &&
    latest.depth
      ? latest
      : undefined;
  const changed =
    source.criteria !== task.criteria || source.title !== task.title;
  const stale =
    source.owner !== task.owner ||
    changed ||
    (parent && parent.id !== prior?.id);
  const closed = task.status === "done" || messages.length >= 12;
  const blocked = closed || stale || overflow;
  return (
    <form
      className="fields"
      onSubmit={(event) => {
        event.preventDefault();
        if (blocked) return;
        const fields = values(event.currentTarget)("agent", "due", "text");
        void save("handoff", {
          task: task.id,
          previous: source.owner,
          ...fields,
          ...(parent && { parent: parent.id }),
          ...(evidence.trim() && { evidence: evidence.trim() }),
          ...(criteria.trim() && { criteria }),
        });
      }}
    >
      <div className="wide">
        <strong>
          {t("Sender")} · {source.owner || "owner"}
        </strong>
        {closed ? (
          <p role="alert">
            {t(
              task.status === "done"
                ? "The task is complete. This draft cannot be sent."
                : "The task has reached its handoff limit.",
            )}
          </p>
        ) : stale ? (
          <>
            <p role="alert">
              {t(
                "The task or previous handoff changed. Review the current task before sending.",
              )}
            </p>
            {changed && (
              <details>
                <summary>{t("Task when the draft was started")}</summary>
                <strong>{source.title}</strong>
                <Json value={source.criteria} />
              </details>
            )}
            {parent && <HandoffRecord message={parent} />}
            <p>
              {t("Owner")} · {task.owner || "owner"}
            </p>
            <button
              type="button"
              onClick={() => {
                review(task);
                continueFrom(undefined);
              }}
            >
              {t("Use current task and clear chain selection")}
            </button>
          </>
        ) : (
          prior && (
            <div className="block">
              <HandoffRecord message={prior} />
              {(prior.depth ?? 0) >= 8 ? (
                <small>
                  {t(
                    "This chain reached its limit. Start a new chain if needed.",
                  )}
                </small>
              ) : (
                <label className="check">
                  <input
                    type="checkbox"
                    checked={!!parent}
                    onChange={(event) =>
                      continueFrom(event.target.checked ? prior : undefined)
                    }
                  />
                  {t("Continue this handoff chain")}
                </label>
              )}
            </div>
          )
        )}
      </div>
      <Field
        name="agent"
        label={t("Recipient")}
        options={s.agents.filter((a) => a.status === "active").map((a) => a.id)}
        required
      />
      <Field name="due" label="Due" kind="date" />
      <Field name="text" label={t("Proposed action")} kind="area" required />
      <label className="wide">
        {t("Evidence references")}
        <textarea
          name="evidence"
          value={evidence}
          onChange={(e) => setEvidence(e.target.value)}
          rows={2}
        />
        <small>
          {evidenceSize} / 2048 {t("bytes")}
        </small>
      </label>
      <label className="wide">
        {t("Override acceptance criteria")}
        <textarea
          name="criteria"
          value={criteria}
          onChange={(e) => setCriteria(e.target.value)}
          rows={2}
        />
        <small>
          {criteriaSize} / 4096 {t("bytes")} ·{" "}
          {t("Leave blank to use the task criteria.")}
        </small>
      </label>
      {overflow && (
        <p className="warn wide" role="alert">
          {t("UTF-8 byte limit exceeded")}
        </p>
      )}
      <div className="actions wide">
        <button className="primary" disabled={blocked}>
          {t("Hand off")}
        </button>
      </div>
    </form>
  );
}
