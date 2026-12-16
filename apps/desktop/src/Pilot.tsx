import { useState, useContext } from "react";
import { ArrowUpRight, RefreshCw } from "lucide-react";
import { Locale, useText } from "./i18n";
import type { Responses, PostMeasurements } from "./generated";
import { useRead, values, type Post, type Save } from "./api";
import { Alert, Card, Field } from "./ui";
import { Pagination } from "./Pagination";
import type { Open } from "./navigation";
import "./Pilot.css";

const labels = {
  prepared_minutes: "Preparation (min)",
  review_minutes: "Review (min)",
  corrections: "Corrections",
  qualified: "Qualified responses",
  approval_seconds: "Approval delay (sec)",
};
type Metric = keyof typeof labels;
type Delivery = Post;
export type Comparison = Responses["post_report"];
const keys = Object.keys(labels) as Metric[];
const manual = keys.filter(
  (k): k is keyof PostMeasurements => k !== "approval_seconds",
);
const words: Record<string, [string, string]> = {
  "Approval delay (sec)": [
    "Freigabedauer (Sek.)",
    "Thời gian chờ duyệt (giây)",
  ],
  "Previous 14 days": ["Vorherige 14 Tage", "14 ngày trước đó"],
  "Last 14 days": ["Letzte 14 Tage", "14 ngày gần đây"],
  Change: ["Differenz", "Thay đổi"],
  Measure: ["Kennzahl", "Chỉ số"],
  Deliveries: ["Veröffentlichungen", "Lượt gửi"],
  Totals: ["Summen", "Tổng"],
  "Per delivery": ["Pro Veröffentlichung", "Trung bình mỗi lượt gửi"],
  "No baseline yet. Change is unknown.": [
    "Noch kein Vergleichszeitraum mit Daten. Die Differenz ist unbekannt.",
    "Chưa có dữ liệu gốc. Chưa xác định được thay đổi.",
  ],
  "Coverage shows measured deliveries out of all receipts. Missing values stay unknown.":
    [
      "Die Abdeckung zeigt erfasste Werte je Veröffentlichung. Fehlende Werte bleiben unbekannt.",
      "Độ phủ cho biết số lượt gửi đã đo trên tổng số biên nhận. Giá trị thiếu vẫn là chưa xác định.",
    ],
  "Approval delay runs from the final submission to approval.": [
    "Die Freigabedauer beginnt mit der letzten Einreichung und endet mit der Freigabe.",
    "Thời gian chờ duyệt tính từ lúc gửi bản cuối đến khi được duyệt.",
  ],
  "Open delivery records": ["Veröffentlichungen ansehen", "Xem biên nhận"],
  "Record unavailable": ["Eintrag nicht verfügbar", "Bản ghi không có sẵn"],
  "Update measurements": ["Messwerte aktualisieren", "Cập nhật số liệu"],
  "Measurement history": ["Frühere Messwerte", "Lịch sử đo lường"],
  "Leave unknown values blank. Count only verified qualified responses, never impressions or drafts.":
    [
      "Unbekannte Werte leer lassen. Nur bestätigte qualifizierte Rückmeldungen zählen, keine Impressionen oder Entwürfe.",
      "Để trống các giá trị chưa biết. Chỉ đếm phản hồi đủ điều kiện đã xác minh, không tính lượt hiển thị hoặc bản nháp.",
    ],
  "Measured outcomes": ["Erfasste Ergebnisse", "Kết quả đo được"],
  "Receipt recorded": ["Nachweis erfasst", "Đã ghi nhận biên nhận"],
  "Updating measurements does not change the receipt or send anything.": [
    "Eine Aktualisierung ändert den Nachweis nicht und versendet nichts.",
    "Cập nhật số liệu không thay đổi biên nhận hay gửi nội dung nào.",
  ],
  Refresh: ["Aktualisieren", "Làm mới"],
};
function usePilot() {
  const lang = useContext(Locale);
  const fallback = useText();
  const t = (key: string) =>
    lang === "en"
      ? key
      : (words[key]?.[lang === "de" ? 0 : 1] ?? fallback(key));
  const date = (seconds: number) =>
    new Date(seconds * 1000).toLocaleString(lang, {
      dateStyle: "medium",
      timeStyle: "short",
    });
  const count = (value: number | null | undefined, delta = false) =>
    value == null
      ? t("Unknown")
      : new Intl.NumberFormat(lang, {
          maximumFractionDigits: 2,
          signDisplay: delta ? "exceptZero" : "auto",
        }).format(value);
  return { t, date, count };
}

export function MetricFields({ record }: { record?: Delivery }) {
  const { t } = usePilot();
  return (
    <>
      <small className="wide">
        {t(
          "Leave unknown values blank. Count only verified qualified responses, never impressions or drafts.",
        )}
      </small>
      {manual.map((k) => (
        <Field
          key={k}
          label={labels[k]}
          kind="number"
          name={k}
          value={record?.[k] ?? undefined}
        />
      ))}
    </>
  );
}
export function DeliveryMetrics({
  record,
  save,
}: {
  record: Delivery;
  save: Save;
}) {
  const { t, date, count } = usePilot();
  const history = record.measurements ?? [];
  const delay =
    record.decided != null &&
    record.submitted != null &&
    record.decided >= record.submitted &&
    record.decided - record.submitted < 172800
      ? record.decided - record.submitted
      : null;
  return (
    <section className="block">
      <h3>{t("Measured outcomes")}</h3>
      <p>
        {t("Receipt recorded")} ·{" "}
        {record.delivered == null ? t("Unknown") : date(record.delivered)}
      </p>
      <p>
        {t(labels.approval_seconds)} · {count(delay)}
      </p>
      {record.team ? (
        manual.map((k) => (
          <p key={k}>
            {t(labels[k])} · {count(record[k])}
          </p>
        ))
      ) : (
        <form
          key={history.length}
          className="fields"
          onSubmit={(e) => {
            e.preventDefault();
            void save("post_metrics", {
              ...values(e.currentTarget)(
                "prepared_minutes",
                "review_minutes",
                "corrections",
                "qualified",
              ),
              id: record.id,
              fingerprint: record.fingerprint,
              measurement_version: String(history.length),
            });
          }}
        >
          <MetricFields record={record} />
          <small className="wide">
            {t(
              "Updating measurements does not change the receipt or send anything.",
            )}
          </small>
          <div className="wide actions">
            <button>{t("Update measurements")}</button>
          </div>
        </form>
      )}
      {history.length > 0 && (
        <details>
          <summary>
            {t("Measurement history")} · {history.length}
          </summary>
          <Pagination
            key={record.id}
            total={history.length}
            label={t("Measurement history")}
          >
            {(start, end) =>
              history.slice(start, end).map((v, index) => (
                <div className="block pilot-measurement" key={start + index}>
                  <strong>
                    v{start + index} · {v.actor} · {date(v.at)}
                  </strong>
                  {manual.map((k) => (
                    <small key={k}>
                      {t(labels[k])} · {count(v.previous[k])}
                    </small>
                  ))}
                </div>
              ))
            }
          </Pagination>
        </details>
      )}
    </section>
  );
}

export function PilotComparison({
  report,
  posts,
  open,
}: {
  report: Comparison;
  posts: Post[];
  open: Open;
}) {
  const { t, count, date } = usePilot();
  const [mean, setMean] = useState(false);
  const { current, previous } = report;
  const windows = [previous, current];
  const byId = new Map(posts.map((post) => [post.id, post]));
  return (
    <>
      <div className="actions">
        {["Totals", "Per delivery"].map((label, i) => (
          <button
            key={label}
            aria-pressed={mean === Boolean(i)}
            className={mean === Boolean(i) ? "primary" : ""}
            onClick={() => setMean(Boolean(i))}
          >
            {t(label)}
          </button>
        ))}
      </div>
      {!previous.deliveries && (
        <p className="warn">{t("No baseline yet. Change is unknown.")}</p>
      )}
      <div className="pilot-table">
        <table aria-label={t("14-day report")}>
          <thead>
            <tr>
              <th scope="col">{t("Measure")}</th>
              {windows.map((w, i) => (
                <th key={i} scope="col">
                  {t(i ? "Last 14 days" : "Previous 14 days")}
                  <small>
                    {date(w.from_exclusive)} – {date(w.through)}
                  </small>
                </th>
              ))}
              <th scope="col">{t("Change")}</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">{t("Deliveries")}</th>
              {windows.map((w, i) => (
                <td key={i}>{count(w.deliveries)}</td>
              ))}
              <td>
                {count(
                  previous.deliveries
                    ? current.deliveries - previous.deliveries
                    : null,
                  true,
                )}
              </td>
            </tr>
            {keys.map((k) => (
              <tr key={k}>
                <th scope="row">{t(labels[k])}</th>
                {windows.map((w, i) => (
                  <td key={i}>
                    {count(mean ? w.mean[k] : w[k])}
                    <small>
                      {w.coverage[k]}/{w.deliveries}
                    </small>
                  </td>
                ))}
                <td>
                  {count(mean ? report.mean_delta[k] : report.delta[k], true)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <small>
        {t(
          "Coverage shows measured deliveries out of all receipts. Missing values stay unknown.",
        )}{" "}
        {t("Approval delay runs from the final submission to approval.")}
      </small>
      {windows.some((w) => w.deliveries > 0) && (
        <details>
          <summary>{t("Open delivery records")}</summary>
          {windows.map((w, i) => {
            const label = t(i ? "Last 14 days" : "Previous 14 days");
            return (
              <div className="block" key={i} role="group" aria-label={label}>
                <strong>
                  {label} · {count(w.deliveries)}
                </strong>
                <Pagination total={w.ids.length} label={label}>
                  {(start, end) =>
                    w.ids.slice(start, end).map((id) => {
                      const record = byId.get(id);
                      // Report and workspace refresh independently. Keep each
                      // ID in its report position even if its receipt is absent.
                      if (record?.status !== "delivered") {
                        return (
                          <p className="pilot-unavailable" key={id}>
                            {id} · {t("Record unavailable")}
                          </p>
                        );
                      }
                      return (
                        <button
                          type="button"
                          className="row"
                          key={id}
                          onClick={() => open({ kind: "post", record })}
                        >
                          <ArrowUpRight />
                          {id} · {record.title}
                        </button>
                      );
                    })
                  }
                </Pagination>
              </div>
            );
          })}
        </details>
      )}
    </>
  );
}

export function Pilot({
  workspace,
  posts,
  open,
}: {
  workspace: string;
  posts: Post[];
  open: Open;
}) {
  const { t } = usePilot();
  const q = useRead(workspace, ["post_report", {}], 60000);
  return (
    <Card title="14-day report">
      <Alert error={q.error} />
      {q.isPending && <p role="status">{t("Loading…")}</p>}
      {q.data?.current && q.data.previous && !q.error && (
        <PilotComparison
          key={workspace}
          report={q.data}
          posts={posts}
          open={open}
        />
      )}
      <button
        className="link"
        disabled={q.isFetching}
        onClick={() => void q.refetch()}
      >
        <RefreshCw />
        {t("Refresh")}
      </button>
    </Card>
  );
}
