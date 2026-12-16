import { useContext, useState } from "react";
import type { SpendRole } from "./generated";
import type { Save, Snapshot, SpendTotals } from "./api";
import { Locale, useText } from "./i18n";
import { Badge, Card, Field } from "./ui";
import { Submit } from "./Editor";
import { Billing } from "./Billing";

const currencies = ["EUR", "USD", "GBP", "VND"];

function Totals({
  totals,
  currency,
}: {
  totals: SpendTotals | SpendRole;
  currency: string;
}) {
  const t = useText();
  const locale = useContext(Locale);
  const money = new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
    currencyDisplay: "code",
  });
  function amount(minor: string | null) {
    if (minor === null || !/^[0-9]+$/.test(minor)) return t("Unknown");
    // The engine sends decimal strings. Do not lose precision by converting
    // large integer balances to floating point.
    const value = BigInt(minor);
    if (currency === "VND") return money.format(value);
    return money
      .formatToParts(value / 100n)
      .map((p) =>
        p.type === "fraction" ? String(value % 100n).padStart(2, "0") : p.value,
      )
      .join("");
  }
  return (
    <>
      {(totals.alert || totals.paused) && (
        <p className="warn" role="status">
          {t(
            totals.exceeded_bound
              ? "Recorded charge exceeds the reservation"
              : totals.paused
                ? "Reservations paused"
                : "Spending alert",
          )}{" "}
          · {totals.alert_percent}%
        </p>
      )}
      <dl className="facts">
        <dt>{t("Monthly")}</dt>
        <dd>{amount(totals.monthly)}</dd>
        <dt>{t("Per run")}</dt>
        <dd>
          {amount(
            "effective_per_run" in totals
              ? totals.effective_per_run
              : totals.per_run,
          )}
        </dd>
        <dt>{t("Confirmed charges")}</dt>
        <dd>{amount(totals.known)}</dd>
        <dt>{t("Reserved")}</dt>
        <dd>{amount(totals.held)}</dd>
        <dt>{t("Unresolved charges")}</dt>
        <dd>{totals.unknown}</dd>
        <dt>{t("Total spent")}</dt>
        <dd>{amount(totals.spent)}</dd>
        <dt>{t("Available")}</dt>
        <dd>
          {amount(
            "effective_remaining" in totals
              ? totals.effective_remaining
              : totals.remaining,
          )}
        </dd>
      </dl>
    </>
  );
}

export function Spending({ s, save }: { s: Snapshot; save: Save }) {
  const t = useText();
  const [agent, select] = useState("");
  if ("error" in s.spend)
    return (
      <Card title="Spending limits">
        <p role="alert">{t(s.spend.error)}</p>
      </Card>
    );
  const ledger = "workspace" in s.spend ? s.spend : undefined;
  const currency = ledger?.currency;
  const configured = !!(
    ledger?.configured &&
    currency &&
    currencies.includes(currency)
  );
  const agents = s.agents.filter((a) => a.kind === "agent");
  const scope = configured && agents.some((a) => a.id === agent) ? agent : "";
  const totals = scope ? ledger?.roles?.[scope] : ledger?.workspace;
  return (
    <Card title="Spending limits">
      <p>
        {t("The ledger records charges separately from the monthly run count.")}
      </p>
      {!configured ? (
        <Badge>Not configured</Badge>
      ) : (
        <>
          <label>
            {t("Budget scope")}
            <select value={scope} onChange={(e) => select(e.target.value)}>
              <option value="">{t("Workspace")}</option>
              {agents.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.id}
                </option>
              ))}
            </select>
          </label>
          <p>
            {ledger?.month} UTC · {currency}
          </p>
          {totals ? (
            <Totals totals={totals} currency={currency} />
          ) : (
            <p>{t("This agent uses the workspace limits.")}</p>
          )}
        </>
      )}
      {configured && currency && !scope && (
        <Billing
          key={s.board.workspace}
          workspace={s.board.workspace}
          currency={currency}
          save={save}
        />
      )}
      <details key={scope || "workspace"}>
        <summary>{t(configured ? "Edit limits" : "Set limits")}</summary>
        <p>
          {t(
            "Integer minor units. A configured limit blocks unpriced model calls.",
          )}
        </p>
        <small>
          {t(
            "Use cents for EUR and USD, pence for GBP and whole đồng for VND. The currency cannot be changed later.",
          )}
        </small>
        <Submit
          save={save}
          command={(pick) => [
            "spend-config",
            {
              ...(scope ? { agent: scope } : {}),
              ...(configured ? { currency } : pick("currency")),
              ...pick("monthly", "per_run", "alert_percent"),
            },
          ]}
          confirm
          key={JSON.stringify([
            scope,
            currency,
            totals?.monthly,
            totals?.per_run,
            totals?.alert_percent,
          ])}
        >
          {!configured && (
            <Field
              label="Currency"
              name="currency"
              options={currencies}
              required
            />
          )}
          <label>
            {t("Monthly")} *
            <input
              name="monthly"
              inputMode="numeric"
              pattern="[0-9]+"
              maxLength={20}
              defaultValue={totals?.monthly}
              required
            />
          </label>
          <label>
            {t("Per run")} *
            <input
              name="per_run"
              inputMode="numeric"
              pattern="[0-9]+"
              maxLength={20}
              defaultValue={totals?.per_run}
              required
            />
          </label>
          <label>
            {t("Alert threshold")} (%) *
            <input
              type="number"
              min={1}
              max={100}
              name="alert_percent"
              defaultValue={totals?.alert_percent ?? 80}
              required
            />
          </label>
        </Submit>
      </details>
    </Card>
  );
}
