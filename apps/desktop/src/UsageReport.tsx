import { useContext, useState } from "react";
import { useRead } from "./api";
import { Locale, useText } from "./i18n";
import { Alert } from "./ui";
import type { UsageRow } from "./generated";
import "./UsageReport.css";

export function UsageReport({ workspace }: { workspace: string }) {
  const t = useText();
  const [open, setOpen] = useState(false);
  return (
    <section className="card usage-report" id="settings-usage" tabIndex={-1}>
      <header>
        <h2>{t("AI usage and costs")}</h2>
        <button
          type="button"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {t(open ? "Hide report" : "Show report")}
        </button>
      </header>
      {open && <Report key={workspace} workspace={workspace} />}
    </section>
  );
}

function Report({ workspace }: { workspace: string }) {
  const t = useText();
  const locale = useContext(Locale);
  const number = new Intl.NumberFormat(locale);
  const count = (value: string) => number.format(BigInt(value));
  const [group, groupBy] = useState("provider");
  const [days, period] = useState("30");
  const query = useRead(workspace, ["usage-report", { group, days }], 60000);
  const data = query.data;
  const total = data?.total;
  const peak = Math.max(1, ...(data?.rows.map((r) => Number(r.tokens)) ?? []));
  const price = (r: UsageRow) =>
    r.estimated_usd == null
      ? t("Unknown")
      : "$" + r.estimated_usd.replace(/(\.\d{2,}?)0+$/, "$1");
  return (
    <>
      <div className="actions">
        <label>
          {t("Period (UTC)")}
          <select value={days} onChange={(e) => period(e.target.value)}>
            <option value="7">{t("Last 7 days")}</option>
            <option value="30">{t("Last 30 days")}</option>
            <option value="90">{t("Last 90 days")}</option>
            <option value="all">{t("All time")}</option>
          </select>
        </label>
        <label>
          {t("Group by")}
          <select value={group} onChange={(e) => groupBy(e.target.value)}>
            {Object.entries({
              provider: t("Provider"),
              model: t("Model"),
              agent: t("Agent"),
              task: t("Task"),
              day: t("Day"),
              week: t("Week"),
              month: t("Month"),
            }).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <button
          type="button"
          disabled={query.isFetching}
          onClick={() => void query.refetch()}
        >
          {t(query.isFetching ? "Loading…" : "Refresh report")}
        </button>
      </div>
      <Alert error={query.error} />
      {total &&
        data &&
        (total.requests === 0 ? (
          <p>{t("No provider requests in this period.")}</p>
        ) : (
          <>
            <dl className="usage-metrics">
              {[
                [t("Requests"), number.format(total.requests)],
                [t("Reported tokens"), count(total.tokens)],
                [t("Estimated API cost (USD)"), price(total)],
                [t("Priced requests"), total.priced + " / " + total.requests],
              ].map(([label, value]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{value}</dd>
                </div>
              ))}
            </dl>
            <p>
              {t(
                "Only supported Claude API requests with complete counts are priced. Confirmed charges appear under Spending limits.",
              )}
            </p>
            {total.incomplete > 0 && (
              <p className="warn">
                {t("Requests with missing counts")} · {total.incomplete}
              </p>
            )}
            <div
              className="usage-scroll"
              tabIndex={0}
              role="region"
              aria-label={t("Reported tokens")}
            >
              <table>
                <thead>
                  <tr>
                    {[
                      t("Group"),
                      t("Requests"),
                      t("Reported tokens"),
                      t("Input tokens"),
                      t("Output tokens"),
                      t("Cache writes"),
                      t("Cache reads"),
                      t("Estimated API cost (USD)"),
                      t("Priced requests"),
                    ].map((label) => (
                      <th key={label} scope="col">
                        {label}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {[total, ...data.rows].map((r, i) => (
                    <tr key={i}>
                      <th scope="row">
                        {i === 0
                          ? t("Workspace")
                          : group === "provider"
                            ? t(r.label)
                            : r.label || t("Unknown")}
                      </th>
                      <td>{r.requests}</td>
                      <td>
                        {count(r.tokens)}
                        {i > 0 && (
                          <progress
                            aria-hidden="true"
                            value={Number(r.tokens)}
                            max={peak}
                          />
                        )}
                      </td>
                      <td>{count(r.input)}</td>
                      <td>{count(r.output)}</td>
                      <td>{count(r.cache_write)}</td>
                      <td>{count(r.cache_read)}</td>
                      <td>{price(r)}</td>
                      <td>{r.priced}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {data.omitted > 0 && (
              <small>
                {t("Additional groups included in totals")} · {data.omitted}
              </small>
            )}
          </>
        ))}
    </>
  );
}
