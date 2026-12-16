import { useContext, useEffect, useRef, useState } from "react";
import { ShieldAlert } from "lucide-react";
import { callProvider, type Snapshot } from "./api";
import { Locale, useText } from "./i18n";
import { Json } from "./ui";

type Props = { s: Snapshot; workspace: string };
type Profile = {
  name: string;
  endpoint: string;
  credential_target: string;
  tool: "echo";
};
type Preview = Pick<Profile, "name" | "endpoint" | "tool"> & {
  task: string;
  agent: string;
  text: string;
  fingerprint: string;
  expires: string;
  cost: "unknown";
};
type Receipt = { outcome: "verified" | "uncertain"; id: string };
type StoredReceipt = {
  tool: string;
  name: string;
  task: string;
  agent: string;
  at: number;
  outcome: string;
};

const labels: Record<string, [string, string]> = {
  "MCP echo test": ["MCP-Echotest", "Kiểm tra phản hồi MCP"],
  "Sending discloses your test text to an external server. Remote charges may apply. Never enter secrets or customer data.":
    [
      "Beim Senden wird der Testtext an einen externen Server weitergegeben. Dabei können Kosten entstehen. Geben Sie keine Geheimnisse oder Kundendaten ein.",
      "Văn bản thử sẽ được gửi đến máy chủ bên ngoài. Có thể phát sinh phí. Không nhập thông tin bí mật hoặc dữ liệu khách hàng.",
    ],
  "Load local MCP profile": [
    "Lokales MCP-Profil laden",
    "Tải hồ sơ MCP cục bộ",
  ],
  "Loading the profile and previewing the test make no network requests.": [
    "Profil und Vorschau werden ohne Netzwerkzugriff geladen.",
    "Tải hồ sơ và xem trước không tạo yêu cầu mạng.",
  ],
  "MCP profile unavailable. Ask your administrator to check the local profile.":
    [
      "MCP-Profil nicht verfügbar. Lassen Sie das lokale Profil von der Administration prüfen.",
      "Không có hồ sơ MCP. Yêu cầu quản trị viên kiểm tra hồ sơ cục bộ.",
    ],
  "Credential target": ["Anmeldeinformationsziel", "Tên thông tin xác thực"],
  "Claim a task for an active agent first.": [
    "Weisen Sie zuerst einem aktiven Agenten eine Aufgabe zu und lassen Sie ihn diese übernehmen.",
    "Hãy để một tác nhân đang hoạt động nhận nhiệm vụ trước.",
  ],
  "Claimed task": ["Übernommene Aufgabe", "Nhiệm vụ đã nhận"],
  "Test text": ["Testtext", "Văn bản thử"],
  "Preview echo": ["Echo prüfen", "Xem trước phản hồi"],
  "Preview unavailable. Check the profile, claim, permissions and budget.": [
    "Keine Vorschau verfügbar. Prüfen Sie Profil, Zuweisung, Berechtigungen und Budget.",
    "Không thể xem trước. Kiểm tra hồ sơ, người nhận, quyền và ngân sách.",
  ],
  "The preview expired or changed. Review the current details before sending.":
    [
      "Die Vorschau ist abgelaufen oder hat sich geändert. Prüfen Sie die aktuellen Angaben vor dem Senden.",
      "Bản xem trước đã hết hạn hoặc thay đổi. Xem lại chi tiết trước khi gửi.",
    ],
  "I authorize disclosing this exact text to this endpoint and accept possible charges.":
    [
      "Ich genehmige die Übermittlung genau dieses Textes an dieses Ziel und akzeptiere mögliche Kosten.",
      "Tôi đồng ý chia sẻ đúng nội dung này với máy chủ này và chấp nhận chi phí có thể phát sinh.",
    ],
  "Send one echo": ["Echo einmal senden", "Gửi thử một lần"],
  "Echo verified": ["Echo bestätigt", "Đã xác minh phản hồi"],
  "Outcome uncertain. Check the server records before taking further action. No automatic retry.":
    [
      "Ergebnis unklar. Prüfen Sie zunächst die Serverprotokolle. Keine automatische Wiederholung.",
      "Chưa rõ kết quả. Kiểm tra nhật ký máy chủ trước khi tiếp tục. Không tự động thử lại.",
    ],
  "Start a new test": ["Neuen Test starten", "Bắt đầu kiểm tra mới"],
  "Sending once…": ["Wird einmal gesendet…", "Đang gửi một lần…"],
  "No local profile. See docs/mcp.md and ask your administrator to configure this workspace.":
    [
      "Kein lokales Profil. Siehe docs/mcp.md. Bitten Sie die Administration um die Einrichtung dieses Arbeitsbereichs.",
      "Chưa có hồ sơ cục bộ. Xem docs/mcp.md và yêu cầu quản trị viên cấu hình không gian này.",
    ],
  "No send. Verify the configured Windows credential with your administrator.":
    [
      "Nicht gesendet. Prüfen Sie die Windows-Anmeldeinformationen mit der Administration.",
      "Chưa gửi. Hãy xác minh thông tin xác thực Windows với quản trị viên.",
    ],
  verified: ["Bestätigt", "Đã xác minh"],
  uncertain: ["Unklar", "Chưa xác định"],
};
function useMcpText() {
  const locale = useContext(Locale);
  const original = useText();
  return (key: string) =>
    locale === "en"
      ? key
      : (labels[key]?.[locale === "de" ? 0 : 1] ?? original(key));
}

function validProfile(profile: Profile) {
  if (
    profile.tool !== "echo" ||
    ![profile.name, profile.endpoint, profile.credential_target].every(
      (v) => typeof v === "string" && v.trim() && !/\p{Bidi_Control}/u.test(v),
    )
  )
    return false;
  const url = new URL(profile.endpoint);
  return (
    url.protocol === "https:" &&
    !url.username &&
    !url.password &&
    !url.search &&
    !url.hash
  );
}

function matches(
  plan: Preview,
  profile: Profile,
  task: string,
  agent: string,
  text: string,
) {
  return (
    plan.task === task &&
    plan.agent === agent &&
    plan.text === text &&
    plan.name === profile.name &&
    plan.endpoint === profile.endpoint &&
    plan.tool === "echo" &&
    plan.cost === "unknown" &&
    typeof plan.fingerprint === "string" &&
    /^[a-f0-9]{64}$/.test(plan.fingerprint) &&
    typeof plan.expires === "string" &&
    /^\d+$/.test(plan.expires) &&
    Number.isFinite(new Date(Number(plan.expires) * 1000).getTime()) &&
    Number(plan.expires) * 1000 > Date.now()
  );
}

const expired =
  "The preview expired or changed. Review the current details before sending.";
const uncertain =
  "Outcome uncertain. Check the server records before taking further action. No automatic retry.";

function Echo({ workspace, s, profile }: { profile: Profile } & Props) {
  const t = useMcpText();
  const locale = useContext(Locale);
  const [id, select] = useState("");
  const [text, edit] = useState("");
  const [review, setReview] = useState<{ plan: Preview; binding: string }>();
  const [consent, allow] = useState(false);
  const [error, fail] = useState("");
  const [pending, wait] = useState<"preview" | "send">();
  const [receipt, finish] = useState<Receipt>();
  const sending = useRef(false);
  const active = new Set(
    s.agents
      .filter((a) => a.kind === "agent" && a.status === "active")
      .map((a) => a.id),
  );
  const tasks = (s.tasks ?? []).filter(
    (a) => a.status === "claimed" && active.has(a.owner),
  );
  const task = tasks.find((a) => a.id === id);
  const policy = (s as Snapshot & { policy?: { version: number } }).policy;
  const binding = JSON.stringify([
    workspace,
    profile,
    task,
    policy?.version,
    s.paused,
    s.events?.[0]?.id,
  ]);
  const plan = review?.binding === binding ? review.plan : undefined;
  const bytes = new TextEncoder().encode(text).length;
  function reset() {
    setReview(undefined);
    allow(false);
    fail("");
  }
  useEffect(() => {
    if (!review) return;
    if (binding !== review.binding) {
      reset();
      fail(expired);
      return;
    }
    const delay = Number(review.plan.expires) * 1000 - Date.now();
    const timer = setTimeout(
      () => {
        reset();
        fail(expired);
      },
      Math.min(2147483647, Math.max(0, delay)),
    );
    return () => clearTimeout(timer);
  }, [review, binding]);
  async function inspect() {
    if (!task || pending || !text.trim() || bytes > 2048 || s.paused) return;
    reset();
    wait("preview");
    try {
      const preview = await callProvider<Preview>(workspace, "mcp-preview", {
        task: id,
        text,
      });
      if (!matches(preview, profile, id, task.owner, text)) {
        fail(expired);
        return;
      }
      setReview({ plan: preview, binding });
    } catch {
      fail(
        "Preview unavailable. Check the profile, claim, permissions and budget.",
      );
    } finally {
      wait(undefined);
    }
  }
  async function send() {
    if (!task || !consent || !plan || pending || sending.current || s.paused)
      return;
    reset();
    if (!matches(plan, profile, id, task.owner, text)) {
      fail(expired);
      return;
    }
    // Consume consent before IPC. No effect or retry policy ever invokes the tool.
    sending.current = true;
    wait("send");
    edit("");
    let result: Receipt | undefined = { outcome: "uncertain", id: "" };
    try {
      const response = await callProvider<Receipt>(workspace, "mcp-echo", {
        task: plan.task,
        text: plan.text,
        fingerprint: plan.fingerprint,
        expires: plan.expires,
        confirm: "invoke-echo",
      });
      if (
        (response.outcome === "verified" || response.outcome === "uncertain") &&
        typeof response.id === "string" &&
        response.id
      )
        result = response;
    } catch (error) {
      // A lost response does not prove that the external server saw no request.
      if (
        error === "device credential unavailable" ||
        error === "invalid bearer credential"
      ) {
        result = undefined;
        fail(
          "No send. Verify the configured Windows credential with your administrator.",
        );
      } else if (
        error === "stale or unconfirmed MCP invocation" ||
        error === "MCP echo denied"
      ) {
        result = undefined;
        fail(expired);
      }
    } finally {
      finish(result);
      wait(undefined);
      if (!result) sending.current = false;
    }
  }
  if (receipt)
    return (
      <>
        {receipt.outcome === "verified" ? (
          <p role="status">{t("Echo verified")}</p>
        ) : (
          <p role="alert">{t(uncertain)}</p>
        )}
        {receipt.id && (
          <small>
            {t("Receipt")} · {receipt.id}
          </small>
        )}
        {receipt.outcome === "verified" && (
          <button
            onClick={() => {
              sending.current = false;
              finish(undefined);
              select("");
            }}
          >
            {t("Start a new test")}
          </button>
        )}
      </>
    );
  if (pending === "send") return <p role="status">{t("Sending once…")}</p>;
  if (s.paused) return <p>{t("Paused")}</p>;
  if (!tasks.length)
    return <p>{t("Claim a task for an active agent first.")}</p>;
  return (
    <fieldset disabled={!!pending} aria-busy={!!pending}>
      <label>
        {t("Claimed task")}
        <select
          value={task?.id ?? ""}
          onChange={(e) => {
            reset();
            select(e.target.value);
            edit("");
          }}
        >
          <option value="">—</option>
          {tasks.map((a) => (
            <option key={a.id} value={a.id}>
              {a.id} · {a.title} · {a.owner}
            </option>
          ))}
        </select>
      </label>
      {task && (
        <>
          <label>
            {t("Test text")}
            <textarea
              rows={3}
              value={text}
              autoComplete="off"
              spellCheck={false}
              aria-invalid={bytes > 2048}
              onChange={(e) => {
                reset();
                edit(e.target.value);
              }}
            />
          </label>
          <small role={bytes > 2048 ? "alert" : undefined}>
            UTF-8 · {bytes}/2048 B
          </small>
          <div className="actions">
            <button disabled={!text.trim() || bytes > 2048} onClick={inspect}>
              {t(pending ? "Loading…" : "Preview echo")}
            </button>
          </div>
        </>
      )}
      {error && <p role="alert">{t(error)}</p>}
      {plan && (
        <>
          <strong>
            {t("Workspace")} · {workspace} / {plan.task} · {plan.agent}
          </strong>
          <p>
            {plan.name} · {plan.tool}
          </p>
          <p>
            {t("Destination")} · {plan.endpoint}
          </p>
          <Json value={plan.text} />
          <small>
            {t("Cost unknown")} · {t("Expires")} ·{" "}
            {new Date(Number(plan.expires) * 1000).toLocaleString(locale)}
          </small>
          <small>{plan.fingerprint}</small>
          <label className="check">
            <input
              type="checkbox"
              checked={consent}
              onChange={(e) => allow(e.target.checked)}
            />
            {t(
              "I authorize disclosing this exact text to this endpoint and accept possible charges.",
            )}
          </label>
          <div className="actions">
            <button onClick={reset}>{t("Cancel")}</button>
            <button className="primary" disabled={!consent} onClick={send}>
              {t("Send one echo")}
            </button>
          </div>
        </>
      )}
    </fieldset>
  );
}

function ProfileLoader({ workspace, s }: Props) {
  const t = useMcpText();
  const locale = useContext(Locale);
  const receipts = Object.entries(
    (s as Snapshot & { toolReceipts?: Record<string, StoredReceipt> })
      .toolReceipts ?? {},
  )
    .filter(([, record]) => record.tool === "echo")
    .sort((a, b) => b[1].at - a[1].at);
  const [profile, set] = useState<Profile>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState("");
  async function load() {
    wait(true);
    fail("");
    try {
      const local = await callProvider<Profile>(workspace, "mcp-profile", {});
      if (!validProfile(local)) throw Error();
      set({
        name: local.name,
        endpoint: local.endpoint,
        tool: local.tool,
        credential_target: local.credential_target,
      });
    } catch (error) {
      fail(
        typeof error === "string" && error.startsWith("No local MCP profile")
          ? "No local profile. See docs/mcp.md and ask your administrator to configure this workspace."
          : "MCP profile unavailable. Ask your administrator to check the local profile.",
      );
    } finally {
      wait(false);
    }
  }
  return (
    <section className="block">
      <h3>{t("MCP echo test")}</h3>
      <p className="warn">
        <ShieldAlert />
        {t(
          "Sending discloses your test text to an external server. Remote charges may apply. Never enter secrets or customer data.",
        )}
      </p>
      {!profile ? (
        <>
          <small>
            {t(
              "Loading the profile and previewing the test make no network requests.",
            )}
          </small>
          <div className="actions">
            <button disabled={busy} onClick={load}>
              {t(busy ? "Loading…" : "Load local MCP profile")}
            </button>
          </div>
          {error && <p role="alert">{t(error)}</p>}
        </>
      ) : (
        <>
          <strong>
            {profile.name} · {profile.tool}
          </strong>
          <p>{profile.endpoint}</p>
          <small>
            {t("Credential target")} · {profile.credential_target}
          </small>
          <Echo {...{ workspace, s, profile }} />
        </>
      )}
      {!!receipts.length && (
        <details>
          <summary>
            {t("History")} · {receipts.length}
          </summary>
          {receipts.map(([id, r]) => (
            <div key={id} className="block">
              <strong>
                {r.name} · {r.task} · {r.agent}
              </strong>
              <p>
                {t(r.outcome === "verified" ? "verified" : "uncertain")} ·{" "}
                {new Date(r.at * 1000).toLocaleString(locale)}
              </p>
              <small>
                {t("Receipt")} · {id}
              </small>
            </div>
          ))}
        </details>
      )}
    </section>
  );
}

export function Mcp(props: Props) {
  return <ProfileLoader key={props.workspace} {...props} />;
}
