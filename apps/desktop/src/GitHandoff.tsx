import { useContext, useState } from "react";
import { Field, Json } from "./ui";
import { type CommandArgs, values, type Save } from "./api";
import { Locale, useText } from "./i18n";

import type { Responses } from "./generated";
export type Handoff = NonNullable<Responses["git-handoff"]>;
const labels: Record<string, [string, string]> = {
  "Manual GitHub follow-up": [
    "Manuelle GitHub-Nachverfolgung",
    "Theo dõi GitHub thủ công",
  ],
  "Offline only. This records your observations and never contacts GitHub.": [
    "Nur offline. Ihre Angaben werden gespeichert, ohne GitHub zu kontaktieren.",
    "Chỉ ngoại tuyến. Ứng dụng ghi nhận thông tin bạn cung cấp mà không kết nối GitHub.",
  ],
  "Account login": ["Kontoname", "Tên tài khoản"],
  "Owner/repository": ["Inhaber/Repository", "Chủ sở hữu/kho mã"],
  "Numeric repository ID": ["Numerische Repository-ID", "Mã số kho mã"],
  "Private Project number (optional)": [
    "Nummer des privaten Projekts (optional)",
    "Số dự án riêng tư (tùy chọn)",
  ],
  "Project node ID": ["Knoten-ID des Projekts", "Mã nút dự án"],
  "Pin target": ["Ziel festlegen", "Ghim đích"],
  "Correct target": ["Ziel korrigieren", "Sửa đích"],
  "Create one draft PR": ["Einen PR-Entwurf erstellen", "Tạo một PR nháp"],
  "Link the repository to the private Project": [
    "Repository mit dem privaten Projekt verknüpfen",
    "Liên kết kho mã với dự án riêng tư",
  ],
  "Add the issue to the private Project": [
    "Ticket zum privaten Projekt hinzufügen",
    "Thêm phiếu vào dự án riêng tư",
  ],
  "Reserve manual follow-up": [
    "Manuelle Aktion vormerken",
    "Ghi nhận bước thủ công",
  ],
  "Compare evidence": ["Nachweise vergleichen", "Đối chiếu bằng chứng"],
  "Remote ticket commit": [
    "Remote-Commit des Tickets",
    "Commit trên nhánh từ xa",
  ],
  "Remote base commit": ["Remote-Basis-Commit", "Commit gốc trên máy chủ"],
  "PR for this branch": ["PR für diesen Branch", "PR cho nhánh này"],
  "No match": ["Kein Treffer", "Không tìm thấy"],
  "One open draft": ["Ein offener Entwurf", "Một bản nháp đang mở"],
  "Draft PR URL": ["URL des PR-Entwurfs", "URL của PR nháp"],
  "Private Project": ["Privates Projekt", "Dự án riêng tư"],
  Unlinked: ["Nicht verknüpft", "Chưa liên kết"],
  "Linked, issue missing": [
    "Verknüpft, Ticket fehlt",
    "Đã liên kết, chưa có phiếu",
  ],
  "Linked, issue present": [
    "Verknüpft, Ticket vorhanden",
    "Đã liên kết, đã có phiếu",
  ],
  "Project item ID": ["Projekt-Eintrags-ID", "Mã mục dự án"],
  "I verified the exact account, permissions, repository, open issue, branches, all PR matches and any private Project IDs.":
    [
      "Ich habe Konto, Berechtigungen, Repository, offenes Ticket, Branches, alle passenden PRs und ggf. private Projekt-IDs geprüft.",
      "Tôi đã kiểm tra tài khoản, quyền, kho mã, phiếu đang mở, nhánh, mọi PR liên quan và mã dự án riêng tư nếu có.",
    ],
  "Outcome uncertain or multiple matches": [
    "Ergebnis unklar oder mehrere Treffer",
    "Kết quả chưa rõ hoặc có nhiều mục trùng",
  ],
  "Manual review required. Do not retry the external action. Check the original account and compare fresh records.":
    [
      "Manuelle Prüfung erforderlich. Externe Aktion nicht wiederholen. Prüfen Sie das ursprüngliche Konto und aktuelle Nachweise.",
      "Cần kiểm tra thủ công. Không lặp lại thao tác bên ngoài. Kiểm tra tài khoản gốc và đối chiếu dữ liệu mới.",
    ],
  "Recorded from manual evidence": [
    "Anhand manueller Nachweise erfasst",
    "Đã ghi nhận từ bằng chứng thủ công",
  ],
  "Waiting for evidence. Do not repeat this action.": [
    "Warte auf Nachweis. Diese Aktion nicht wiederholen.",
    "Đang chờ bằng chứng. Không lặp lại thao tác này.",
  ],
  "I have checked this exact action and target.": [
    "Ich habe diese Aktion und das Ziel geprüft.",
    "Tôi đã kiểm tra đúng thao tác và đích này.",
  ],
  "Review expired. Compare evidence again.": [
    "Prüfung abgelaufen. Nachweise erneut vergleichen.",
    "Xét duyệt hết hạn. Đối chiếu lại bằng chứng.",
  ],
  "Last recorded draft": [
    "Zuletzt erfasster Entwurf",
    "Bản nháp được ghi nhận gần nhất",
  ],
  "Pinned target": ["Festgelegtes Ziel", "Đích đã ghim"],
};
const actions = {
  draft: "Create one draft PR",
  link_project: "Link the repository to the private Project",
  add_issue: "Add the issue to the private Project",
};
function recoveryReason(code: string, t: (key: string) => string) {
  switch (code) {
    case "incomplete_inventory":
      return t("The comparison is incomplete.");
    case "access_or_issue_changed":
      return t("Write access or issue status has changed.");
    case "target_changed":
      return t("The observations differ from the pinned target.");
    case "pull_conflict":
      return t("The pull request records conflict.");
    case "item_conflict":
      return t("The project item records conflict.");
    case "project_conflict":
      return t("Check project privacy, edit access and the repository link.");
    case "outcome_unknown":
      return t("The outcome of the reserved action is unconfirmed.");
    case "restored_history":
      return t("The handoff history was restored from a backup.");
    default:
      return "";
  }
}
export function GitHandoff({
  record: h,
  save,
  task,
  head,
}: {
  record?: Handoff;
  save: Save;
  task: string;
  head: string;
}) {
  const locale = useContext(Locale);
  const fallback = useText();
  const t = (key: string) =>
    locale === "en"
      ? key
      : (labels[key]?.[locale === "de" ? 0 : 1] ?? fallback(key));
  const [expanded, show] = useState(false);
  const [pull, setPull] = useState("");
  const [board, setBoard] = useState("");
  const [approved, allow] = useState(false);
  const send = (
    phase: string,
    args: Omit<
      CommandArgs<"git-handoff">,
      "task" | "head" | "version" | "phase"
    > = {},
  ) =>
    void save("git-handoff", {
      task,
      head,
      version: String(h?.version ?? 0),
      phase,
      ...args,
    });
  const action = h?.pending ?? h?.next;
  return (
    <details
      onToggle={(e) => {
        show(e.currentTarget.open);
        allow(false);
      }}
    >
      <summary>{t("Manual GitHub follow-up")}</summary>
      {expanded && (
        <>
          <p>
            {t(
              "Offline only. This records your observations and never contacts GitHub.",
            )}
          </p>
          {!h ? (
            <form
              className="fields"
              onSubmit={(e) => {
                e.preventDefault();
                send(
                  "pin",
                  values(e.currentTarget)(
                    "account",
                    "repository",
                    "repository_id",
                    "project",
                    "project_id",
                  ),
                );
              }}
            >
              <Field name="account" label={t("Account login")} required />
              <Field name="repository" label={t("Owner/repository")} required />
              <Field
                name="repository_id"
                label={t("Numeric repository ID")}
                required
              />
              <Field
                name="project"
                label={t("Private Project number (optional)")}
              />
              <Field name="project_id" label={t("Project node ID")} />
              <button>{t("Pin target")}</button>
            </form>
          ) : (
            <>
              <p>{t("Pinned target")}</p>
              <Json value={h.target} />
              {h.status === "check" && (
                <button type="button" onClick={() => send("unpin")}>
                  {t("Correct target")}
                </button>
              )}
              {h.pull && (
                <p>
                  {t("Last recorded draft")} · {h.pull}
                </p>
              )}
              {h.item && (
                <p>
                  {t("Project item ID")} · {h.item}
                </p>
              )}
              {h.status === "recorded" && (
                <p>{t("Recorded from manual evidence")}</p>
              )}
              {h.status === "escalate" && (
                <p className="warn" role="alert">
                  {t(
                    "Manual review required. Do not retry the external action. Check the original account and compare fresh records.",
                  )}{" "}
                  {recoveryReason(h.reason, t)} · {h.reason}
                </p>
              )}
              {h.status === "pending" && (
                <p className="warn">
                  {t("Waiting for evidence. Do not repeat this action.")}
                </p>
              )}
              {action && <strong>{t(actions[action])}</strong>}
              {h.status === "preview" &&
                (h.expires * 1000 > Date.now() ? (
                  <div className="block">
                    <small>{h.fingerprint}</small>
                    <label className="check">
                      <input
                        type="checkbox"
                        checked={approved}
                        onChange={(e) => allow(e.target.checked)}
                      />
                      {t("I have checked this exact action and target.")}
                    </label>
                    <button
                      disabled={!approved}
                      type="button"
                      onClick={() => {
                        allow(false);
                        if (h.expires * 1000 > Date.now())
                          send("mark", { fingerprint: h.fingerprint });
                      }}
                    >
                      {t("Reserve manual follow-up")}
                    </button>
                  </div>
                ) : (
                  <p>{t("Review expired. Compare evidence again.")}</p>
                ))}
              <form
                className="fields"
                onChange={() => allow(false)}
                onSubmit={(e) => {
                  e.preventDefault();
                  const pick = values(e.currentTarget);
                  const fields = pick("head", "base");
                  const target = {
                    ...h.target,
                    head: fields.head,
                    base: fields.base,
                  };
                  const observation = {
                    target,
                    complete: true,
                    may_write: true,
                    issue_open: true,
                    pulls:
                      pull === "draft"
                        ? [
                            {
                              url: pick("url").url,
                              open: true,
                              draft: true,
                              head: target.head,
                              base: target.base,
                            },
                          ]
                        : [],
                    board: target.project
                      ? {
                          private: true,
                          editable: true,
                          linked: board !== "no",
                          items: board === "item" ? [pick("item").item] : [],
                        }
                      : null,
                  };
                  send("observe", { observation: JSON.stringify(observation) });
                }}
              >
                <Field name="head" label={t("Remote ticket commit")} required />
                <Field name="base" label={t("Remote base commit")} required />
                <label>
                  {t("PR for this branch")}
                  <select
                    value={pull}
                    required
                    onChange={(e) => setPull(e.target.value)}
                  >
                    <option value="">—</option>
                    <option value="none">{t("No match")}</option>
                    <option value="draft">{t("One open draft")}</option>
                  </select>
                </label>
                {pull === "draft" && (
                  <Field name="url" label={t("Draft PR URL")} required />
                )}
                {h.target.project && (
                  <label>
                    {t("Private Project")}
                    <select
                      value={board}
                      required
                      onChange={(e) => setBoard(e.target.value)}
                    >
                      <option value="">—</option>
                      <option value="no">{t("Unlinked")}</option>
                      <option value="linked">
                        {t("Linked, issue missing")}
                      </option>
                      <option value="item">{t("Linked, issue present")}</option>
                    </select>
                  </label>
                )}
                {board === "item" && (
                  <Field name="item" label={t("Project item ID")} required />
                )}
                <label className="check wide">
                  <input type="checkbox" required />
                  {t(
                    "I verified the exact account, permissions, repository, open issue, branches, all PR matches and any private Project IDs.",
                  )}
                </label>
                <button>{t("Compare evidence")}</button>
                <button
                  type="button"
                  onClick={() =>
                    send("observe", {
                      observation: JSON.stringify({
                        target: h.target,
                        complete: false,
                        may_write: false,
                        issue_open: false,
                        pulls: [],
                        board: null,
                      }),
                    })
                  }
                >
                  {t("Outcome uncertain or multiple matches")}
                </button>
              </form>
            </>
          )}
        </>
      )}
    </details>
  );
}
