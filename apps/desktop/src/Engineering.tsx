import { useContext, useState, type ReactNode } from "react";
import {
  FileDiff,
  GitBranch,
  GitCommitHorizontal,
  GitPullRequestDraft,
  TriangleAlert,
} from "lucide-react";
import { call, values, type Save, type Snapshot } from "./api";
import type { Task } from "./generated";
import { Alert, Card, Field, Json } from "./ui";
import { Locale, useText } from "./i18n";
import { GitHandoff, type Handoff } from "./GitHandoff";

interface Ticket {
  task: string;
  agent: string;
  path: string;
  parent: string;
  issue: string;
  base: string;
  branch: string;
  worktree: string;
  tests: string;
  file: string;
  evidence: string;
  tree: string;
  fingerprint: string;
  expires: number;
  status: string;
  receipt: string;
  started?: number;
  reviewer?: string;
  handoff?: Handoff;
}
type Props = { s: Snapshot; workspace: string; save: Save };
type TicketProps = { ticket: Ticket; save: Save; workspace: string };
type ReviewedChange = { ticket: Ticket; diff: string };
type Changes = {
  files: { path: string; kind: "added" | "modified"; staged: boolean }[];
  unsupported: number;
};

const translations: Record<string, [string, string]> = {
  "Local Git tickets": ["Lokale Git-Tickets", "Phiếu Git cục bộ"],
  "Only use repositories you trust. No network, push or pull request.": [
    "Nur vertrauenswürdige Repositorys auswählen. Kein Netzwerkzugriff, Push oder Pull Request.",
    "Chỉ dùng kho mã bạn tin cậy. Không kết nối mạng, đẩy mã hay tạo yêu cầu hợp nhất.",
  ],
  "Claim a task in Work to start a ticket.": [
    "Übernehmen Sie zuerst eine Aufgabe unter Aufgaben.",
    "Nhận nhiệm vụ trong Công việc để bắt đầu một phiếu.",
  ],
  "Worktree parent folder": [
    "Übergeordneter Worktree-Ordner",
    "Thư mục cha của worktree",
  ],
  "Use an existing folder outside the repository.": [
    "Wählen Sie einen vorhandenen Ordner außerhalb des Repositorys.",
    "Chọn thư mục có sẵn bên ngoài kho mã.",
  ],
  "Issue number": ["Ticketnummer", "Số phiếu"],
  "Test plan": ["Testplan", "Kế hoạch kiểm thử"],
  "Preview ticket": ["Ticket prüfen", "Xem trước phiếu"],
  "Refresh plan": ["Plan aktualisieren", "Cập nhật kế hoạch"],
  "Create worktree": ["Worktree erstellen", "Tạo worktree"],
  "I reviewed the repository instructions, branch, revision and worktree path.":
    [
      "Ich habe die Anweisungen im Repository, Branch, Revision und Worktree-Pfad geprüft.",
      "Tôi đã kiểm tra hướng dẫn của kho mã, nhánh, phiên bản và đường dẫn worktree.",
    ],
  "Base revision": ["Basisrevision", "Phiên bản gốc"],
  Worktree: ["Worktree", "Worktree"],
  "Edit or add text files in this worktree and run your checks manually.": [
    "Bearbeiten oder ergänzen Sie Textdateien in diesem Worktree und führen Sie die Prüfungen manuell aus.",
    "Chỉnh sửa hoặc thêm tệp văn bản trong worktree này và tự chạy kiểm tra.",
  ],
  "File paths": ["Dateipfade", "Đường dẫn tệp"],
  "List changes": ["Änderungen anzeigen", "Liệt kê thay đổi"],
  "Use one relative path per line, up to 16 files. Separate folders with /.": [
    "Ein relativer Pfad pro Zeile, maximal 16 Dateien. Ordner mit / trennen.",
    "Nhập mỗi đường dẫn tương đối trên một dòng, tối đa 16 tệp. Dùng / để phân tách thư mục.",
  ],
  "Check paths for duplicates or unsupported names.": [
    "Prüfen Sie die Pfade auf Duplikate oder unzulässige Namen.",
    "Kiểm tra tên không hợp lệ hoặc đường dẫn trùng lặp.",
  ],
  "No candidate files.": ["Keine passenden Dateien.", "Không có tệp phù hợp."],
  "Unsupported entries": [
    "Nicht unterstützte Einträge",
    "Mục không được hỗ trợ",
  ],
  added: ["Neu", "Đã thêm"],
  modified: ["Geändert", "Đã sửa"],
  "Successful check evidence": [
    "Nachweis erfolgreicher Prüfungen",
    "Bằng chứng kiểm tra thành công",
  ],
  "I verified the change against the acceptance criteria.": [
    "Ich habe die Änderung anhand der Abnahmekriterien geprüft.",
    "Tôi đã đối chiếu thay đổi với các tiêu chí nghiệm thu.",
  ],
  "Stage files": ["Dateien vormerken", "Đưa các tệp vào vùng chờ"],
  "Stage again": ["Erneut vormerken", "Đưa lại vào vùng chờ"],
  "Review staged diff": [
    "Vorgemerkte Änderungen prüfen",
    "Duyệt thay đổi trong vùng chờ",
  ],
  "Staged tree": ["Vorgemerkter Verzeichnisbaum", "Cây tệp trong vùng chờ"],
  "This review is stale. Refresh it before continuing.": [
    "Diese Prüfung ist veraltet. Aktualisieren Sie sie vor dem Fortfahren.",
    "Lượt duyệt đã cũ. Hãy tải lại trước khi tiếp tục.",
  ],
  "Review unavailable. Inspect the worktree and stage again.": [
    "Prüfung nicht verfügbar. Kontrollieren Sie den Worktree und merken Sie die Änderung erneut vor.",
    "Không thể duyệt. Kiểm tra worktree và đưa lại tệp vào vùng chờ.",
  ],
  "Requires an existing local Git identity. No remote will be updated.": [
    "Erfordert eine bestehende lokale Git-Identität. Kein Remote wird geändert.",
    "Cần có danh tính Git cục bộ. Kho từ xa không thay đổi.",
  ],
  "I approve exactly this diff and its test evidence.": [
    "Ich genehmige genau diese Änderungen und ihre Prüfnachweise.",
    "Tôi duyệt chính xác thay đổi và bằng chứng kiểm thử này.",
  ],
  "Commit locally": ["Lokal committen", "Tạo commit cục bộ"],
  "Local commit": ["Lokaler Commit", "Commit cục bộ"],
  "Interrupted operation. Check its result before retrying.": [
    "Vorgang unterbrochen. Prüfen Sie das Ergebnis vor dem nächsten Versuch.",
    "Thao tác bị gián đoạn. Kiểm tra kết quả trước khi thử lại.",
  ],
  "Reconciliation becomes available two minutes after the operation starts.": [
    "Der Status kann zwei Minuten nach dem Start abgeglichen werden.",
    "Có thể đối chiếu hai phút sau khi thao tác bắt đầu.",
  ],
  "Git actions are paused for this workspace.": [
    "Git-Aktionen sind für diesen Arbeitsbereich pausiert.",
    "Các thao tác Git bị tạm dừng trong không gian này.",
  ],
  "Use a named branch and an existing repository-local Git identity. Do not enter credentials or private logs.":
    [
      "Verwenden Sie einen benannten Branch und eine vorhandene lokale Git-Identität des Repositorys. Keine Zugangsdaten oder privaten Protokolle eingeben.",
      "Dùng nhánh có tên và danh tính Git đã cấu hình trong kho mã này. Không nhập thông tin xác thực hay nhật ký riêng tư.",
    ],
  "Review required": ["Prüfung erforderlich", "Cần duyệt"],
  "Commit message": ["Commit-Nachricht", "Nội dung commit"],
  Reviewer: ["Prüfer", "Người duyệt"],
  "No current approval. Preview again before continuing.": [
    "Keine gültige Freigabe. Bitte vor dem Fortfahren erneut prüfen.",
    "Chưa có phê duyệt hợp lệ. Xem trước lại trước khi tiếp tục.",
  ],
  "This diff includes hidden formatting characters. Review the file manually.":
    [
      "Diese Änderung enthält unsichtbare Formatierungszeichen. Bitte prüfen Sie die Datei manuell.",
      "Thay đổi này chứa ký tự định dạng ẩn. Hãy kiểm tra tệp theo cách thủ công.",
    ],
  Reconcile: ["Status abgleichen", "Đối chiếu trạng thái"],
  "The claimant has changed. Check the original worktree before proceeding.": [
    "Die Zuständigkeit hat sich geändert. Prüfen Sie zuerst den ursprünglichen Worktree.",
    "Người nhận nhiệm vụ đã thay đổi. Hãy kiểm tra worktree ban đầu trước khi tiếp tục.",
  ],
  planned: ["Geplant", "Đã lập kế hoạch"],
  ready: ["Bereit", "Sẵn sàng"],
  staged: ["Vorgemerkt", "Trong vùng chờ"],
  committed: ["Committet", "Đã commit"],
  "checking-out": ["Worktree wird erstellt", "Đang tạo worktree"],
  staging: ["Datei wird vorgemerkt", "Đang đưa tệp vào vùng chờ"],
  committing: ["Commit läuft", "Đang tạo commit"],
};
function useGitText() {
  const lang = useContext(Locale);
  const fallback = useText();
  return (key: string) =>
    lang === "en"
      ? key
      : (translations[key]?.[lang === "de" ? 0 : 1] ?? fallback(key));
}

function Plan({
  task,
  ticket,
  save,
}: {
  task: string;
  ticket?: Ticket;
  save: Save;
}) {
  const t = useGitText();
  return (
    <form
      className="fields"
      aria-label={t("Preview ticket")}
      onSubmit={(e) => {
        e.preventDefault();
        void save("git-plan", {
          ...values(e.currentTarget)("path", "parent", "issue", "tests"),
          task,
        });
      }}
    >
      <small className="wide">
        {t(
          "Use a named branch and an existing repository-local Git identity. Do not enter credentials or private logs.",
        )}
      </small>
      <Field
        name="path"
        label={t("Repository folder")}
        value={ticket?.path}
        required
      />
      <Field
        name="parent"
        label={t("Worktree parent folder")}
        hint={t("Use an existing folder outside the repository.")}
        value={ticket?.parent}
        required
      />
      <label>
        {t("Issue number")}
        <input
          name="issue"
          inputMode="numeric"
          pattern="[1-9][0-9]*"
          maxLength={20}
          defaultValue={ticket?.issue}
          required
        />
      </label>
      <label className="wide">
        {t("Test plan")}
        <textarea
          name="tests"
          rows={3}
          maxLength={4096}
          defaultValue={ticket?.tests}
          required
        />
      </label>
      <div className="wide actions">
        <button>
          <GitPullRequestDraft />
          {t(ticket ? "Refresh plan" : "Preview ticket")}
        </button>
      </div>
    </form>
  );
}

function Approval({
  ticket,
  save,
  commit = false,
}: Pick<TicketProps, "ticket" | "save"> & { commit?: boolean }) {
  const t = useGitText();
  const locale = useContext(Locale);
  const [approved, accept] = useState(false);
  const expired = ticket.expires * 1000 <= Date.now();
  if (!ticket.expires || !ticket.fingerprint)
    return (
      <p className="warn">
        {t("No current approval. Preview again before continuing.")}
      </p>
    );
  return (
    <>
      <small>
        {t(expired ? "Expired" : "Expires")} ·{" "}
        {new Date(ticket.expires * 1000).toLocaleString(locale)} ·{" "}
        {ticket.fingerprint}
      </small>
      {!expired && ticket.fingerprint && (
        <>
          <label className="check">
            <input
              type="checkbox"
              checked={approved}
              onChange={(e) => accept(e.target.checked)}
            />
            {t(
              commit
                ? "I approve exactly this diff and its test evidence."
                : "I reviewed the repository instructions, branch, revision and worktree path.",
            )}
          </label>
          <button
            className="primary"
            type="button"
            disabled={!approved}
            onClick={() => {
              accept(false);
              if (approved && ticket.expires * 1000 > Date.now())
                void save(commit ? "git-commit" : "git-checkout", {
                  task: ticket.task,
                  fingerprint: ticket.fingerprint,
                });
            }}
          >
            {commit ? <GitCommitHorizontal /> : <GitBranch />}
            {t(commit ? "Commit locally" : "Create worktree")}
          </button>
        </>
      )}
    </>
  );
}

function validPaths(paths: string[]) {
  return (
    paths.length > 0 &&
    paths.length <= 16 &&
    new Set(paths.map((p) => p.toUpperCase())).size === paths.length &&
    paths.every((p) => {
      const parts = p.split("/");
      return (
        new TextEncoder().encode(p).length <= 240 &&
        parts.length <= 8 &&
        parts.every(
          (part) =>
            new TextEncoder().encode(part).length <= 128 &&
            /^[\p{L}\p{N}_][\p{L}\p{N}_. -]*$/u.test(part) &&
            !/[. ]$/.test(part) &&
            !/^(?:con|nul|aux|prn|(?:com|lpt)[0-9¹²³]|credentials|secrets|id_rsa|id_ed25519|id_ecdsa) *(?:\.|$)/i.test(
              part,
            ) &&
            !/(?:^|\.)(?:key|pem|pfx|p12|db|sqlite|sqlite3|env)$/i.test(part),
        )
      );
    })
  );
}
function Stage({ ticket, save, workspace }: TicketProps) {
  const t = useGitText();
  const [verified, attest] = useState(false);
  const [text, update] = useState(ticket.file);
  const [changes, setChanges] = useState<Changes>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState<unknown>();
  const paths = text ? text.replace(/\n$/, "").split("\n") : [];
  const valid = validPaths(paths);
  function edit(value: string) {
    attest(false);
    update(value);
  }
  async function inspect() {
    wait(true);
    fail(undefined);
    attest(false);
    setChanges(undefined);
    try {
      setChanges(
        await call<Changes>(workspace, "git-diff", {
          task: ticket.task,
          list: "true",
        }),
      );
    } catch (error) {
      fail(error);
    } finally {
      wait(false);
    }
  }
  return (
    <form
      className="fields"
      aria-label={t("Stage files")}
      onSubmit={(e) => {
        e.preventDefault();
        if (!verified || !valid || busy) return;
        attest(false);
        void save("git-stage", {
          ...values(e.currentTarget)("evidence"),
          file: paths.join("\n"),
          task: ticket.task,
        });
      }}
    >
      <p className="wide">
        {t(
          "Edit or add text files in this worktree and run your checks manually.",
        )}
      </p>
      <div className="wide">
        <button type="button" disabled={busy} onClick={inspect}>
          <FileDiff />
          {t(busy ? "Loading…" : "List changes")}
        </button>
        {error !== undefined && <Alert error={error} />}
        {changes && (
          <>
            {changes.files.length === 0 && <p>{t("No candidate files.")}</p>}
            {changes.files.map(({ path, kind, staged }) => (
              <label key={path} className="check">
                <input
                  type="checkbox"
                  checked={paths.includes(path)}
                  disabled={paths.length >= 16 && !paths.includes(path)}
                  onChange={(e) =>
                    edit(
                      (e.target.checked
                        ? [...paths, path]
                        : paths.filter((p) => p !== path)
                      ).join("\n"),
                    )
                  }
                />
                <code>{path}</code> · {t(kind)} {staged && " · " + t("staged")}
              </label>
            ))}
            {changes.unsupported > 0 && (
              <p className="warn">
                {t("Unsupported entries")} · {changes.unsupported}
              </p>
            )}
          </>
        )}
      </div>
      <label className="wide">
        {t("File paths")}
        <textarea
          name="file"
          onChange={(e) => edit(e.target.value)}
          rows={4}
          maxLength={4096}
          aria-invalid={!!text && !valid}
          required
          value={text}
          placeholder={"src/main.rs\ntests/regression.rs"}
        />
        <small>
          {t(
            "Use one relative path per line, up to 16 files. Separate folders with /.",
          )}
        </small>
        {text && !valid && (
          <small className="warn">
            {t("Check paths for duplicates or unsupported names.")}
          </small>
        )}
      </label>
      <label className="wide">
        {t("Successful check evidence")}
        <textarea
          name="evidence"
          onChange={() => attest(false)}
          rows={3}
          maxLength={4096}
          required
        />
      </label>
      <div className="wide">
        <label className="check">
          <input
            type="checkbox"
            required
            checked={verified}
            onChange={(e) => attest(e.target.checked)}
          />
          {t("I verified the change against the acceptance criteria.")}
        </label>
        <button disabled={!verified || !valid || busy}>
          {t(ticket.status === "staged" ? "Stage again" : "Stage files")}
        </button>
      </div>
    </form>
  );
}

function Review({ workspace, ticket, save }: TicketProps) {
  const t = useGitText();
  const [loading, wait] = useState(false);
  const [error, fail] = useState<unknown>();
  const [diff, show] = useState("");
  async function read() {
    wait(true);
    show("");
    fail(undefined);
    try {
      const { ticket: current, diff } = await call<ReviewedChange>(
        workspace,
        "git-diff",
        { task: ticket.task },
      );
      if (
        !diff ||
        current.status !== "staged" ||
        current.task !== ticket.task ||
        current.fingerprint !== ticket.fingerprint ||
        current.tree !== ticket.tree ||
        current.file !== ticket.file ||
        current.evidence !== ticket.evidence
      )
        throw t("This review is stale. Refresh it before continuing.");
      if (/\p{Bidi_Control}/u.test(diff))
        throw t(
          "This diff includes hidden formatting characters. Review the file manually.",
        );
      show(diff);
    } catch (error) {
      fail(error);
    } finally {
      wait(false);
    }
  }
  return (
    <>
      <p>{t("File paths")}</p>
      <Json value={ticket.file} />
      <small>
        {t("Staged tree")} · {ticket.tree}
      </small>
      <p>{t("Successful check evidence")}</p>
      <Json value={ticket.evidence} />
      <button onClick={read} disabled={loading}>
        <FileDiff />
        {t(loading ? "Loading…" : "Review staged diff")}
      </button>
      {error !== undefined && (
        <>
          <Alert error={error} />
          <p>
            {t("Review unavailable. Inspect the worktree and stage again.")}
          </p>
        </>
      )}
      {diff && (
        <>
          <Json value={diff} />
          <p>
            {t("Commit message")} · Resolve ticket #{ticket.issue}
          </p>
          <p>
            {t(
              "Requires an existing local Git identity. No remote will be updated.",
            )}
          </p>
          <Approval ticket={ticket} save={save} commit />
        </>
      )}
      <details
        onChange={() => show("")}
        onToggle={(e) => {
          if (e.currentTarget.open) show("");
        }}
      >
        <summary>{t("Stage again")}</summary>
        <Stage ticket={ticket} save={save} workspace={workspace} />
      </details>
    </>
  );
}

function TicketDetails({
  ticket,
  workspace,
  save,
  eligible,
}: TicketProps & { eligible: boolean }) {
  const t = useGitText();
  const [planEdit, markEdit] = useState(false);
  const recovery = ["checking-out", "committing", "staging"].includes(
    ticket.status,
  );
  let action: ReactNode;
  if (ticket.status === "committed")
    action = (
      <>
        <p>{t("Local commit")}</p>
        <Json value={ticket.receipt} />
        <p>{t("File paths")}</p>
        <Json value={ticket.file} />
        {ticket.reviewer && (
          <small>
            {t("Reviewer")} · {ticket.reviewer}
          </small>
        )}
        <p>{t("Successful check evidence")}</p>
        <Json value={ticket.evidence} />
        {eligible && (
          <GitHandoff
            key={ticket.handoff?.version ?? 0}
            record={ticket.handoff}
            task={ticket.task}
            head={ticket.receipt}
            save={save}
          />
        )}
      </>
    );
  else if (!eligible)
    action = (
      <p className="warn">
        {t(
          "The claimant has changed. Check the original worktree before proceeding.",
        )}
      </p>
    );
  else if (recovery) {
    const pending = ((ticket.started ?? 0) + 120) * 1000 > Date.now();
    action = (
      <>
        <p className="warn">
          <TriangleAlert />
          {t(
            pending
              ? "Reconciliation becomes available two minutes after the operation starts."
              : "Interrupted operation. Check its result before retrying.",
          )}
        </p>
        <button
          disabled={pending}
          onClick={() => save("git-reconcile", { task: ticket.task })}
        >
          {t("Reconcile")}
        </button>
      </>
    );
  } else if (ticket.status === "planned")
    action = (
      <>
        {!planEdit && <Approval {...{ ticket, save }} />}
        <details onChange={() => markEdit(true)}>
          <summary>{t("Refresh plan")}</summary>
          <Plan task={ticket.task} ticket={ticket} save={save} />
        </details>
      </>
    );
  else if (ticket.status === "ready")
    action = <Stage {...{ ticket, save, workspace }} />;
  else if (ticket.status === "staged")
    action = <Review {...{ workspace, ticket, save }} />;
  return (
    <div className="block">
      <strong>
        #{ticket.issue} · {ticket.agent} · {t(ticket.status)}
      </strong>
      <p>
        {t("Repository folder")} · {ticket.path}
      </p>
      <p>
        {t("Branch")} · {ticket.branch}
      </p>
      <small>
        {t("Base revision")} · {ticket.base}
      </small>
      <p>{t("Worktree")}</p>
      <Json value={ticket.worktree} />
      <p>{t("Test plan")}</p>
      <Json value={ticket.tests} />
      {action}
    </div>
  );
}

export function Engineering({ s, workspace, save }: Props) {
  const t = useGitText();
  const [id, select] = useState("");
  const [busy, wait] = useState(false);
  const engineering = (s as Snapshot & { engineering?: { tickets: Ticket[] } })
    .engineering;
  if (!engineering) return null;
  const { tickets } = engineering;
  const byTask = new Map(tickets.map((ticket) => [ticket.task, ticket]));
  const active = new Set(
    s.agents.filter((a) => a.status === "active").map((a) => a.id),
  );
  const claimed = (task: Task) =>
    task.status === "claimed" && active.has(task.owner);
  const choices = s.tasks.filter((a) => claimed(a) || byTask.has(a.id));
  const task = choices.find((a) => a.id === id);
  const ticket = task ? byTask.get(task.id) : undefined;
  const submit: Save = async (...command) => {
    if (busy) return;
    wait(true);
    try {
      await save(...command);
    } finally {
      wait(false);
    }
  };
  return (
    <Card title={t("Local Git tickets")}>
      <p>
        {t(
          "Only use repositories you trust. No network, push or pull request.",
        )}
      </p>
      {!choices.length ? (
        <small>{t("Claim a task in Work to start a ticket.")}</small>
      ) : (
        <fieldset
          disabled={busy}
          aria-busy={busy}
          aria-label={t("Local Git tickets")}
        >
          <label>
            {t("Task")}
            <select
              value={task?.id ?? ""}
              onChange={(e) => select(e.target.value)}
            >
              <option value="">—</option>
              {choices.map((a) => {
                const existing = byTask.get(a.id);
                return (
                  <option key={a.id} value={a.id}>
                    {a.id} · {a.title} · {a.owner}
                    {existing ? " · " + t(existing.status) : ""}
                  </option>
                );
              })}
            </select>
          </label>
          {busy && <p role="status">{t("Loading…")}</p>}
          {s.paused && (
            <p className="warn">
              {t("Git actions are paused for this workspace.")}
            </p>
          )}
          {task && (
            <fieldset disabled={s.paused}>
              <p>
                {t("Acceptance criteria")} · {task.criteria || "—"}
              </p>
              {ticket ? (
                <TicketDetails
                  key={JSON.stringify([
                    workspace,
                    id,
                    ticket.status,
                    ticket.fingerprint,
                  ])}
                  ticket={ticket}
                  workspace={workspace}
                  eligible={claimed(task) && task.owner === ticket.agent}
                  save={submit}
                />
              ) : (
                <Plan key={id} task={task.id} save={submit} />
              )}
            </fieldset>
          )}
        </fieldset>
      )}
    </Card>
  );
}
