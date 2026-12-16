import { useContext, useRef, useState } from "react";
import { call, type Save } from "./api";
import type { BillingReview } from "./generated";
import { Locale, useText } from "./i18n";
import { Alert } from "./ui";

const translations = {
  "Reconcile a statement": ["Abrechnung abgleichen", "Đối soát bảng kê"],
  "Paste verified charges in minor units. Leave out personal data, credentials and uncertain amounts. Unmatched holds remain reserved.":
    [
      "Geprüfte Beträge in kleinen Währungseinheiten einfügen. Persönliche Daten, Zugangsdaten und unklare Beträge weglassen. Offene Reservierungen bleiben bestehen.",
      "Dán các khoản phí đã xác minh theo đơn vị tiền nhỏ nhất. Bỏ qua dữ liệu cá nhân, thông tin đăng nhập và số tiền chưa rõ. Các khoản chưa khớp vẫn được giữ.",
    ],
  "Statement JSON": ["Abrechnung als JSON", "Bảng kê JSON"],
  "Match charges": ["Beträge zuordnen", "Khớp các khoản phí"],
  "Already recorded": ["Bereits verbucht", "Đã ghi nhận"],
  "Statement total": ["Gesamtsumme", "Tổng bảng kê"],
  "Confirm workspace ID": [
    "Arbeitsbereichs-ID bestätigen",
    "Xác nhận mã không gian làm việc",
  ],
  "Record matched charges": [
    "Zugeordnete Beträge verbuchen",
    "Ghi nhận các khoản phí đã khớp",
  ],
  "Verified amount": ["Geprüfter Betrag", "Số tiền đã xác minh"],
  "Limits and charges are in minor units. This only updates local records.": [
    "Grenzen und Beträge in kleinen Währungseinheiten. Nur lokale Einträge werden aktualisiert.",
    "Hạn mức và khoản phí dùng đơn vị tiền nhỏ nhất. Chỉ cập nhật bản ghi cục bộ.",
  ],
} as const;

export function Billing({
  workspace,
  currency,
  save,
}: {
  workspace: string;
  currency: string;
  save: Save;
}) {
  const language = useContext(Locale);
  const t = (key: keyof typeof translations) =>
    language === "en" ? key : translations[key][language === "de" ? 0 : 1];
  const common = useText();
  const [statement, change] = useState("");
  const [confirmation, confirm] = useState("");
  const [review, show] = useState<BillingReview>();
  const [error, fail] = useState<unknown>();
  const [waiting, wait] = useState(false);
  const epoch = useRef(0);
  async function match() {
    const request = ++epoch.current;
    wait(true);
    fail(undefined);
    show(undefined);
    confirm("");
    try {
      const result = await call(workspace, "spend-preview", { statement });
      if (request !== epoch.current) return;
      if (result.workspace !== workspace || result.currency !== currency)
        throw new Error("Invalid workspace page");
      show(result);
    } catch (e) {
      if (request === epoch.current) fail(e);
    } finally {
      if (request === epoch.current) wait(false);
    }
  }
  return (
    <details>
      <summary>{t("Reconcile a statement")}</summary>
      <p>
        {t(
          "Paste verified charges in minor units. Leave out personal data, credentials and uncertain amounts. Unmatched holds remain reserved.",
        )}
      </p>
      <label>
        {t("Statement JSON")}
        <textarea
          rows={5}
          autoComplete="off"
          spellCheck={false}
          maxLength={65536}
          value={statement}
          placeholder={JSON.stringify({
            workspace,
            currency,
            rows: [
              {
                reference: "invoice-01",
                run: "sample-01",
                agent: "cmo",
                month: "2026-01",
                actual: "98",
              },
            ],
          })}
          onChange={(e) => {
            epoch.current++;
            change(e.target.value);
            show(undefined);
            fail(undefined);
            wait(false);
            confirm("");
          }}
        />
      </label>
      <button
        type="button"
        disabled={!statement.trim() || waiting}
        onClick={() => void match()}
      >
        {t("Match charges")}
      </button>
      {error != null && <Alert error={error} />}
      {review && (
        <>
          <p>
            {t(
              "Limits and charges are in minor units. This only updates local records.",
            )}
          </p>
          <p>
            {t("Statement total")} · {currency} {review.total}
          </p>
          {review.rows.map((row) => (
            <div className="node" key={row.run}>
              <strong>
                {row.reference} · {row.run}
              </strong>
              <p>
                {row.agent} · {row.month} UTC
              </p>
              <p>
                {common("Reserved")} {row.bound} · {t("Verified amount")}{" "}
                {row.actual}
              </p>
              {row.exceeded_bound && (
                <p role="alert" className="warn">
                  {common("Recorded charge exceeds the reservation")}
                </p>
              )}
              {row.already_matched && <small>{t("Already recorded")}</small>}
            </div>
          ))}
          {review.rows.some((row) => !row.already_matched) && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (confirmation !== workspace || !workspace) return;
                show(undefined);
                confirm("");
                void save("spend-reconcile", {
                  statement,
                  confirm: workspace,
                  fingerprint: review.fingerprint,
                });
              }}
            >
              <label>
                {t("Confirm workspace ID")} · {workspace}
                <input
                  autoComplete="off"
                  value={confirmation}
                  onChange={(e) => confirm(e.target.value)}
                  required
                />
              </label>
              <button disabled={confirmation !== workspace || !workspace}>
                {t("Record matched charges")}
              </button>
            </form>
          )}
        </>
      )}
    </details>
  );
}
