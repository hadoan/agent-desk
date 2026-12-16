import { useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { Clock3, Server } from "lucide-react";
import { call, values, type Fields, faultInfo } from "./api";
import { Locale, useText } from "./i18n";
import type {
  Task,
  TeamOperation,
  TeamPost,
  TeamReview as Review,
} from "./generated";
import { Badge, Card, Field, Json, Empty, useWarning } from "./ui";

type Lease = { task: string; token: string; end: number };
type Send = (command: TeamOperation) => void;
type View =
  | { kind: "tasks"; rows: Task[] }
  | { kind: "reviews"; rows: Review[] }
  | { kind: "post_list"; rows: TeamPost[] }
  | { kind: "create" }
  | { kind: "lease"; lease: Lease }
  | { kind: "health"; capabilities: string[] };
const devicePattern =
  /^[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/i;
const copy: Record<string, [string, string]> = {
  "Team service": ["Teamdienst", "Dịch vụ nhóm"],
  "Check service": ["Dienst prüfen", "Kiểm tra dịch vụ"],
  "Server capabilities do not grant access.": [
    "Serverfunktionen erteilen keine Berechtigungen.",
    "Tính năng máy chủ không cấp quyền truy cập.",
  ],
  "Server busy. Try again later.": [
    "Server ausgelastet. Später erneut versuchen.",
    "Máy chủ bận. Thử lại sau.",
  ],
  "Enrolled device ID": ["Registrierte Geräte-ID", "Mã thiết bị đã đăng ký"],
  "Use your public device UUID. Never paste the device secret here.": [
    "Geben Sie die öffentliche Geräte-UUID ein. Fügen Sie hier niemals das Gerätegeheimnis ein.",
    "Nhập UUID công khai của thiết bị. Không dán mã bí mật vào đây.",
  ],
  Enrollment: ["Geräteregistrierung", "Đăng ký thiết bị"],
  "Pinned TLS is required. Verify the server’s public certificate with the administrator and place it in your personal data folder (Settings → Diagnostics) as":
    [
      "Festes TLS-Zertifikat erforderlich. Prüfen Sie das öffentliche Serverzertifikat mit der Administration und speichern Sie es im persönlichen Datenordner (Einstellungen → Diagnose) unter",
      "Cần chứng chỉ TLS đã ghim. Xác minh chứng chỉ công khai của máy chủ với quản trị viên rồi lưu vào thư mục dữ liệu cá nhân (Cài đặt → Chẩn đoán) với tên",
    ],
  "Certificate missing or untrusted. Verify the pinned server certificate.": [
    "Zertifikat fehlt oder ist nicht vertrauenswürdig. Prüfen Sie das hinterlegte Serverzertifikat.",
    "Thiếu chứng chỉ hoặc không tin cậy. Kiểm tra chứng chỉ máy chủ đã ghim.",
  ],
  "The team administrator enrolls this device. Save the secret separately as a Windows generic credential named":
    [
      "Der Teamadministrator registriert dieses Gerät. Speichern Sie das Geheimnis separat als allgemeine Windows-Anmeldeinformation mit dem Namen",
      "Quản trị viên nhóm đăng ký thiết bị này. Lưu mã bí mật riêng trong Windows dưới dạng thông tin xác thực chung có tên",
    ],
  "Enrollment determines the server workspace and permissions. This panel never uploads local tasks.":
    [
      "Die Registrierung bestimmt den Arbeitsbereich und die Berechtigungen auf dem Server. Lokale Aufgaben werden hier nie hochgeladen.",
      "Thông tin đăng ký xác định không gian và quyền trên máy chủ. Bảng này không tải nhiệm vụ cục bộ lên.",
    ],
  "Load tasks": ["Aufgaben laden", "Tải nhiệm vụ"],
  "Load reviews": ["Prüfungen laden", "Tải yêu cầu duyệt"],
  "Release queue": ["Freigabewarteschlange", "Hàng đợi phát hành"],
  "Submit evidence": ["Nachweis einreichen", "Gửi bằng chứng"],
  "Clear session": ["Sitzung leeren", "Xóa phiên"],
  "No connection requested": [
    "Keine Verbindung angefordert",
    "Chưa yêu cầu kết nối",
  ],
  "Server response received": [
    "Serverantwort erhalten",
    "Đã nhận phản hồi từ máy chủ",
  ],
  "Server confirmed the change. Reload the list to see current data.": [
    "Der Server hat die Änderung bestätigt. Laden Sie die Liste erneut.",
    "Máy chủ xác nhận thay đổi. Tải lại danh sách để xem dữ liệu mới.",
  ],
  "Offline. No changes were queued. Refresh before retrying.": [
    "Offline. Keine Änderungen vorgemerkt. Vor einem erneuten Versuch aktualisieren.",
    "Ngoại tuyến. Không có thay đổi nào được xếp hàng. Tải lại trước khi thử lại.",
  ],
  "Access denied. Check your grant or revoked membership.": [
    "Zugriff verweigert. Prüfen Sie Berechtigung und Mitgliedschaft.",
    "Truy cập bị từ chối. Kiểm tra quyền hoặc tư cách thành viên đã bị thu hồi.",
  ],
  "Credential missing or rejected. Check Windows Credential Manager.": [
    "Anmeldeinformationen fehlen oder wurden abgelehnt. Prüfen Sie die Windows-Anmeldeinformationsverwaltung.",
    "Thiếu hoặc bị từ chối thông tin xác thực. Kiểm tra Windows Credential Manager.",
  ],
  "Conflict. Reload before trying again.": [
    "Konflikt. Vor dem nächsten Versuch neu laden.",
    "Xung đột. Tải lại trước khi thử lại.",
  ],
  "Lease unavailable, expired or stale. Reload tasks.": [
    "Gerätefreigabe nicht verfügbar oder abgelaufen. Aufgaben neu laden.",
    "Phiên giữ việc không khả dụng, hết hạn hoặc đã cũ. Tải lại nhiệm vụ.",
  ],
  "Unconfirmed response. Check server state before retrying.": [
    "Unbestätigte Antwort. Serverstatus vor dem nächsten Versuch prüfen.",
    "Phản hồi chưa được xác nhận. Kiểm tra trạng thái máy chủ trước khi thử lại.",
  ],
  "Request lease": ["Gerätefreigabe anfordern", "Yêu cầu phiên giữ việc"],
  "Lease expires": ["Gerätefreigabe endet", "Phiên giữ việc hết hạn"],
  "Relinquish lease": ["Gerätefreigabe zurückgeben", "Trả phiên giữ việc"],
  "The server checks ownership and expiry. Leaving this panel forgets the lease.":
    [
      "Der Server prüft Zuständigkeit und Ablauf. Beim Verlassen wird die lokale Gerätefreigabe vergessen.",
      "Máy chủ kiểm tra người phụ trách và hạn. Rời bảng này sẽ quên phiên giữ việc.",
    ],
  "I completed this task.": [
    "Ich habe diese Aufgabe erledigt.",
    "Tôi đã hoàn thành nhiệm vụ này.",
  ],
  "Submit to team": ["An Team senden", "Gửi tới nhóm"],
  "This is a server snapshot. Reload to check for changes.": [
    "Dies ist ein Serverstand. Zum Prüfen auf Änderungen neu laden.",
    "Đây là dữ liệu tại thời điểm truy vấn. Tải lại để kiểm tra thay đổi.",
  ],
  "Use a valid device UUID.": [
    "Gültige Geräte-UUID eingeben.",
    "Dùng UUID thiết bị hợp lệ.",
  ],
  "Review the exact content and destination before deciding.": [
    "Prüfen Sie vor der Entscheidung den genauen Inhalt und das Ziel.",
    "Kiểm tra kỹ nội dung và nơi nhận trước khi quyết định.",
  ],
  "Request too large. Shorten the submission.": [
    "Anfrage zu groß. Kürzen Sie den Inhalt.",
    "Yêu cầu quá lớn. Hãy rút ngắn nội dung.",
  ],
};
function useTeamText() {
  const language = useContext(Locale);
  const t = useText();
  return (key: string) =>
    language === "en"
      ? key
      : (copy[key]?.[language === "de" ? 0 : 1] ?? t(key));
}

function failure(error: unknown, operation: TeamOperation["operation"]) {
  // Never put raw transport messages, credentials, or lease values into the DOM.
  const code = faultInfo(error)?.code;
  if (code === "lease_busy" || code === "stale_lease")
    return "Lease unavailable, expired or stale. Reload tasks.";
  if (code === "refresh_required")
    return "Conflict. Reload before trying again.";
  if (code === "invalid_certificate")
    return "Certificate missing or untrusted. Verify the pinned server certificate.";
  if (code === "offline")
    return "Offline. No changes were queued. Refresh before retrying.";
  if (code === "invalid_credential")
    return "Credential missing or rejected. Check Windows Credential Manager.";
  if (code === "busy") return "Server busy. Try again later.";
  if (code === "denied")
    return "Access denied. Check your grant or revoked membership.";
  if (["lease", "complete", "relinquish"].includes(operation))
    return "Lease unavailable, expired or stale. Reload tasks.";
  if (code === "conflict") return "Conflict. Reload before trying again.";
  return "Unconfirmed response. Check server state before retrying.";
}

function Decision({
  send,
  record,
  post = false,
}: {
  send: Send;
  record: Review | TeamPost;
  post?: boolean;
}) {
  const t = useTeamText();
  const locale = useContext(Locale);
  const { id, fingerprint, expires } = record;
  const expired = Date.now() >= expires * 1000;
  const choices = post
    ? ["approve", "reject", "changes"]
    : ["approved", "rejected", "changes"];
  return (
    <>
      <small>
        {t(expired ? "Expired" : "Expires")} ·{" "}
        {new Date(expires * 1000).toLocaleString(locale)} · {fingerprint}
      </small>
      {!expired && fingerprint && (
        <>
          <p>
            {t("Review the exact content and destination before deciding.")}
          </p>
          <div className="actions">
            {["Approve", "Reject", "Request changes"].map((label, i) => (
              <button
                key={label}
                className={i === 0 ? "primary" : ""}
                onClick={() =>
                  send({
                    operation: post ? "post_decide" : "decide",
                    id,
                    fingerprint,
                    decision: choices[i],
                  })
                }
              >
                {t(label)}
              </button>
            ))}
          </div>
        </>
      )}
    </>
  );
}

function Write({
  children,
  command,
  send,
}: {
  children: ReactNode;
  command: (pick: Fields) => TeamOperation;
  send: Send;
}) {
  const t = useTeamText();
  const [confirm, review] = useState(false);
  return (
    <form
      className="fields"
      autoComplete="off"
      onChange={() => review(false)}
      onSubmit={(e) => {
        e.preventDefault();
        if (!confirm) {
          review(true);
          return;
        }
        review(false);
        send(command(values(e.currentTarget)));
      }}
    >
      {children}
      <div className="wide actions">
        {confirm && (
          <button type="button" onClick={() => review(false)}>
            {t("Cancel")}
          </button>
        )}
        <button className="primary">
          {t(confirm ? "Confirm" : "Submit to team")}
        </button>
      </div>
    </form>
  );
}

function Release({ post: p, send }: { post: TeamPost; send: Send }) {
  const t = useTeamText();
  const [edit, choose] = useState<"release" | "marketing">();
  const revision = { id: p.id, revision: String(p.revision) };
  return (
    <details>
      <summary>
        {p.title} · v{p.revision} · {t(p.status)}
      </summary>
      <p>
        {t("Evidence")} · {p.evidence}
      </p>
      <p>
        {t("Live confirmation")} · {p.live || "—"}
      </p>
      <small>
        {t("Submitted by")} · {p.team?.submitted_by} / {t("Confirmed by")} ·{" "}
        {p.team?.confirmed_by || "—"} / {t("Edited by")} ·{" "}
        {p.team?.edited_by || "—"}
      </small>
      <p>
        {t("Destination")} · {p.destination}
      </p>
      <Json value={p.copy} />
      <div className="actions">
        <button
          aria-pressed={edit === "release"}
          onClick={() => choose(edit === "release" ? undefined : "release")}
        >
          {t("Live confirmation")}
        </button>
        {p.live && (
          <button
            aria-pressed={edit === "marketing"}
            onClick={() =>
              choose(edit === "marketing" ? undefined : "marketing")
            }
          >
            {t("Edit")}
          </button>
        )}
      </div>
      {edit === "release" && (
        <Write
          command={(pick) => ({
            operation: "post_confirm",
            ...revision,
            ...pick("live"),
          })}
          send={send}
        >
          <Field name="live" label="Live confirmation" required />
        </Write>
      )}
      {edit === "marketing" && (
        <Write
          command={(pick) => ({
            operation: "post_edit",
            ...revision,
            ...pick("copy", "destination"),
          })}
          send={send}
        >
          <Field name="copy" label="Copy" kind="area" value={p.copy} required />
          <Field
            name="destination"
            label="Destination"
            value={p.destination}
            required
          />
        </Write>
      )}
      {!edit && p.status === "pending" && p.team?.edited_by && (
        <Decision send={send} record={p} post />
      )}
      {!edit && p.status === "approved" && p.expires * 1000 > Date.now() && (
        <Write
          command={(pick) => ({
            operation: "post_receipt",
            id: p.id,
            fingerprint: p.fingerprint,
            ...pick(
              "receipt",
              "prepared_minutes",
              "review_minutes",
              "corrections",
              "qualified",
            ),
          })}
          send={send}
        >
          <Field name="receipt" label="Receipt" required />
          <Field
            name="prepared_minutes"
            label="Preparation (min)"
            kind="number"
          />
          <Field name="review_minutes" label="Review (min)" kind="number" />
          <Field name="corrections" label="Corrections" kind="number" />
          <Field name="qualified" label="Qualified responses" kind="number" />
        </Write>
      )}
    </details>
  );
}

function LeaseActions({ lease, send }: { lease: Lease; send: Send }) {
  const t = useTeamText();
  const lang = useContext(Locale);
  const [done, setDone] = useState(false);
  const args = { task: lease.task, lease: lease.token };
  return (
    <>
      <strong>{lease.task}</strong>
      <p>
        <Clock3 /> {t("Lease expires")} ·{" "}
        {new Date(lease.end).toLocaleTimeString(lang)}
      </p>
      <small>
        {t(
          "The server checks ownership and expiry. Leaving this panel forgets the lease.",
        )}
      </small>
      <label className="check">
        <input
          type="checkbox"
          checked={done}
          onChange={(e) => setDone(e.target.checked)}
        />
        {t("I completed this task.")}
      </label>
      <div className="actions">
        <button
          className="primary"
          disabled={!done}
          onClick={() => send({ operation: "complete", ...args })}
        >
          {t("Complete")}
        </button>
        <button onClick={() => send({ operation: "relinquish", ...args })}>
          {t("Relinquish lease")}
        </button>
      </div>
    </>
  );
}

export function Team({ workspace }: { workspace: string }) {
  return <Session key={workspace} workspace={workspace} />;
}

function Session({ workspace }: { workspace: string }) {
  const t = useTeamText();
  const [device, setDevice] = useState("");
  const [view, setView] = useState<View>();
  const [problem, fail, reference] = useWarning();
  const [status, notify] = useState("No connection requested");
  const [busy, wait] = useState(false);
  const lock = useRef(false);
  const valid = devicePattern.test(device);
  const lease = view?.kind === "lease" ? view.lease : undefined;
  function clear(id = "") {
    setView(undefined);
    fail("");
    notify("No connection requested");
    setDevice(id);
  }
  useEffect(() => {
    if (!lease) return;
    const expire = () => {
      if (Date.now() >= lease.end && !lock.current) {
        setView(undefined);
        notify("");
        fail("Lease unavailable, expired or stale. Reload tasks.");
      }
    };
    const timer = setInterval(expire, 500);
    return () => clearInterval(timer);
  }, [lease]);

  async function request(args: TeamOperation) {
    if (lock.current || !valid) return;
    const { operation } = args;
    if (new TextEncoder().encode(JSON.stringify(args)).length > 8192) {
      fail("Request too large. Shorten the submission.");
      return;
    }
    lock.current = true;
    wait(true);
    fail("");
    notify("");
    const start = Date.now();
    try {
      if (lease && start >= lease.end) throw Error("expired");
      if (operation === "health") {
        const result = await call(workspace, "team-call", { ...args, device });
        if (!("capabilities" in result)) throw Error("invalid");
        const { capabilities } = result;
        if (
          !Array.isArray(capabilities) ||
          capabilities.some((c) => typeof c !== "string")
        )
          throw Error("invalid");
        setView({ kind: "health", capabilities });
        notify("Server response received");
      } else if (
        operation === "tasks" ||
        operation === "reviews" ||
        operation === "post_list"
      ) {
        const view =
          operation === "tasks"
            ? ({
                kind: operation,
                rows: await call(workspace, "team-call", { ...args, device }),
              } as const)
            : operation === "reviews"
              ? ({
                  kind: operation,
                  rows: await call(workspace, "team-call", { ...args, device }),
                } as const)
              : ({
                  kind: operation,
                  rows: await call(workspace, "team-call", { ...args, device }),
                } as const);
        if (
          !Array.isArray(view.rows) ||
          view.rows.some((row) => !row || typeof row.id !== "string")
        )
          throw Error("invalid");
        if (
          view.kind === "post_list" &&
          view.rows.some(
            (p) =>
              !Number.isSafeInteger(p.revision) ||
              !p.team ||
              [p.team.submitted_by, p.team.confirmed_by, p.team.edited_by].some(
                (value) => typeof value !== "string",
              ),
          )
        )
          throw Error("invalid");
        setView(view);
        notify("This is a server snapshot. Reload to check for changes.");
      } else if (operation === "lease") {
        const result = await call(workspace, "team-call", { ...args, device });
        if (!("lease" in result) || !("expires_in" in result))
          throw Error("invalid");
        const { lease: token, expires_in: ttl } = result;
        if (
          typeof token !== "string" ||
          !devicePattern.test(token) ||
          typeof ttl !== "number" ||
          !Number.isInteger(ttl) ||
          ttl <= 0 ||
          ttl > 90 ||
          start + ttl * 1000 <= Date.now()
        )
          throw Error("invalid");
        setView({
          kind: "lease",
          lease: { task: args.task, token, end: start + ttl * 1000 },
        });
        notify("Server response received");
      } else {
        const result = await call(workspace, "team-call", { ...args, device });
        if (!result || typeof result !== "object") throw Error("invalid");
        setView(undefined);
        notify(
          "Server confirmed the change. Reload the list to see current data.",
        );
      }
    } catch (error) {
      setView(undefined);
      fail(failure(error, operation), error);
    } finally {
      lock.current = false;
      wait(false);
    }
  }
  return (
    <Card title={t("Team service")}>
      <p>
        <Server /> https://127.0.0.1:39147 · v1
      </p>
      <small>
        {t(
          "Enrollment determines the server workspace and permissions. This panel never uploads local tasks.",
        )}
      </small>
      <details>
        <summary>{t("Enrollment")}</summary>
        <p>
          {t(
            "The team administrator enrolls this device. Save the secret separately as a Windows generic credential named",
          )}
        </p>
        <code>
          AgentDesk/team/{workspace}/{valid ? device : "<device UUID>"}
        </code>
        <p>
          {t(
            "Pinned TLS is required. Verify the server’s public certificate with the administrator and place it in your personal data folder (Settings → Diagnostics) as",
          )}
        </p>
        <code>
          team-{workspace}-{valid ? device : "<device UUID>"}.pem
        </code>
      </details>
      <fieldset disabled={busy} aria-busy={busy}>
        <label>
          {t("Enrolled device ID")}
          <input
            autoComplete="off"
            spellCheck={false}
            value={device}
            disabled={!!lease}
            onChange={(e) => clear(e.target.value.trim().toLowerCase())}
            maxLength={36}
            aria-invalid={!!device && !valid}
          />
        </label>
        <small>
          {t(
            device && !valid
              ? "Use a valid device UUID."
              : "Use your public device UUID. Never paste the device secret here.",
          )}
        </small>
        {!lease && (
          <div className="actions">
            <button
              disabled={!valid}
              onClick={() => request({ operation: "health" })}
            >
              {t("Check service")}
            </button>
            <button
              disabled={!valid}
              onClick={() => request({ operation: "tasks" })}
            >
              {t("Load tasks")}
            </button>
            <button
              disabled={!valid}
              onClick={() => request({ operation: "reviews" })}
            >
              {t("Load reviews")}
            </button>
            <button
              disabled={!valid}
              onClick={() => request({ operation: "post_list" })}
            >
              {t("Release queue")}
            </button>
            <button
              disabled={!valid}
              onClick={() => {
                setView({ kind: "create" });
                fail("");
                notify("");
              }}
            >
              {t("Submit evidence")}
            </button>
            {device && (
              <button onClick={() => clear()}>{t("Clear session")}</button>
            )}
          </div>
        )}
        {problem && (
          <p role="alert">
            {t(problem)}
            {reference}
          </p>
        )}
        {(status || busy) && (
          <small role="status">{t(busy ? "Loading…" : status)}</small>
        )}
        {view && "rows" in view && !view.rows.length && <Empty />}
        {view?.kind === "health" && (
          <>
            <p>{t("Server capabilities do not grant access.")}</p>
            <small>{view.capabilities.join(" · ")}</small>
          </>
        )}
        {lease && <LeaseActions lease={lease} send={request} />}
        {view?.kind === "tasks" &&
          view.rows.map((a) => (
            <details key={a.id}>
              <summary>
                {a.id} · {a.title} <Badge>{a.status}</Badge>
              </summary>
              <p>
                {t("Owner")} · {a.owner || t("Unassigned")}
              </p>
              <p>
                {t("Acceptance criteria")} · {a.criteria}
              </p>
              {a.status === "open" && (
                <button
                  onClick={() => request({ operation: "claim", task: a.id })}
                >
                  {t("Claim")}
                </button>
              )}
              {a.status === "claimed" && (
                <button
                  onClick={() => request({ operation: "lease", task: a.id })}
                >
                  {t("Request lease")}
                </button>
              )}
            </details>
          ))}
        {view?.kind === "reviews" &&
          view.rows.map((r) => (
            <details key={r.id}>
              <summary>
                {r.task} · {r.agent} · {t(r.runtime)}
              </summary>
              <p>
                {t("Destination")} · {r.destination}
              </p>
              <Json value={r.text} />
              <Decision send={request} record={r} />
            </details>
          ))}
        {view?.kind === "post_list" && (
          <>
            <p className="warn">{t("Manual delivery only")}</p>
            {view.rows.map((p) => (
              <Release key={p.id + p.revision} post={p} send={request} />
            ))}
          </>
        )}
        {view?.kind === "create" && (
          <Write
            command={(pick) => ({
              operation: "post_create",
              ...pick("title", "destination", "copy", "evidence"),
            })}
            send={request}
          >
            <Field label="Title" name="title" required />
            <Field label="Destination" name="destination" required />
            <Field label="Copy" name="copy" kind="area" required />
            <Field label="Evidence" name="evidence" required />
          </Write>
        )}
      </fieldset>
    </Card>
  );
}
