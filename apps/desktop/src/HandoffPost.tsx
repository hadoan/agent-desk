import { useState } from "react";
import { ClipboardCopy, ExternalLink, Send } from "lucide-react";
import { call, useRead, type Save } from "./api";
import type { HandoffCard } from "./generated";
import { useStamp, useText } from "./i18n";
import { Alert } from "./ui";

type Props = { card: HandoffCard; workspace: string };

function defaultLink(destination: string) {
  const link = destination.trim();
  if (!link.startsWith("https://") || /[\s\\"<>]/.test(link)) return "";
  try {
    const url = new URL(link);
    if (
      url.username ||
      url.password ||
      url.hostname.startsWith("[") ||
      /^\d+(?:\.\d+){3}$/.test(url.hostname)
    )
      return "";
    return link;
  } catch {
    return "";
  }
}

export function HandoffLinks({
  card,
  workspace,
  composer,
}: Props & { composer?: string }) {
  const t = useText();
  const [error, fail] = useState<unknown>();
  const [copyStatus, setCopyStatus] = useState("");
  const prefill =
    composer === "x-reply"
      ? "Prefill X reply"
      : composer === "x-post"
        ? "Prefill X post"
        : composer === "reddit-post"
          ? "Prefill Reddit post"
          : undefined;
  async function open(field: string) {
    fail(undefined);
    try {
      await call(workspace, "handoffs-open", {
        id: card.id,
        revision: String(card.revision),
        field,
      });
    } catch (err) {
      fail(err);
    }
  }
  const reply =
    /^https:\/\/(?:www\.|old\.)?reddit\.com\/r\/[a-z\d_]+\/comments\/[a-z\d]+(?:\/|$)/i.test(
      card.destination,
    );
  const links = [
    ["destination", card.destination, "Open destination"],
    ["reference", card.reference.trim().split(/\s+/)[0], "Open reference"],
    [
      "permalink",
      card.posted?.permalink === defaultLink(card.destination)
        ? undefined
        : card.posted?.permalink,
      "Open published post",
    ],
  ] as const;
  return (
    <>
      <div className="actions handoff-links">
        {reply && !card.posted && card.status !== "skipped" && (
          <button
            type="button"
            className="primary"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(card.text);
              } catch {
                setCopyStatus("Copy manually");
                return;
              }
              setCopyStatus("Draft copied. Press Ctrl+V in the reply box.");
              await open("destination");
            }}
          >
            <ClipboardCopy />
            {t("Copy and open Reddit")}
          </button>
        )}
        {prefill && !card.posted && card.status !== "skipped" && (
          <button
            type="button"
            className="primary"
            onClick={() => open("compose")}
          >
            <ExternalLink />
            {t(prefill)}
          </button>
        )}
        {links.map(([field, raw, label]) => {
          if (!raw?.startsWith("https://") || /[\s\\]/.test(raw)) return null;
          let url: URL;
          try {
            url = new URL(raw);
          } catch {
            return null;
          }
          if (url.username || url.password) return null;
          return (
            <button
              type="button"
              className="handoff-link"
              key={field}
              title={raw}
              onClick={() => open(field)}
            >
              <ExternalLink />
              {t(label)} · {url.hostname}
            </button>
          );
        })}
      </div>
      {copyStatus && <small role="status">{t(copyStatus)}</small>}
      {prefill && (
        <small>
          {t(
            "Prefill puts the saved draft in the browser URL. Check the account and destination before posting.",
          )}
        </small>
      )}
      <Alert error={error} />
    </>
  );
}

export function PostedHandoff({ card, workspace }: Props) {
  const t = useText();
  const stamp = useStamp();
  const receipt = card.posted;
  if (!receipt) return null;
  return (
    <article className="handoff-card">
      <strong>{card.title}</strong>
      <p>
        {t("Posted manually")} · {stamp(receipt.at)}
      </p>
      <HandoffLinks card={card} workspace={workspace} />
      {receipt.permalink && <p>{receipt.permalink}</p>}
      <pre>{receipt.text}</pre>
      {receipt.note && <p>{receipt.note}</p>}
      <small>
        {t("Team notified")} · {receipt.recipients.join(", ")} ·{" "}
        {receipt.objective}
      </small>
    </article>
  );
}

export function ReportPost({ card, workspace, save }: Props & { save: Save }) {
  const t = useText();
  const [objective, setObjective] = useState("");
  const [confirmed, confirm] = useState(false);
  const { data, error, isPending } = useRead(workspace, ["objectives", {}]);
  const linked = card.run
    ? data?.objectives.find((g) => g.steps.some((s) => s.run_id === card.run))
    : undefined;
  const active = data?.objectives.filter((g) => g.status === "active") ?? [];
  const goal = linked ?? active.find((g) => g.id === objective);
  if (isPending) return <p>{t("Loading…")}</p>;
  if (error) return <Alert error={error} />;
  if ((linked?.status && linked.status !== "active") || !active.length)
    return <p>{t("An active objective is required.")}</p>;
  const recipients = [...new Set([goal?.lead, card.agent].filter(Boolean))];
  const destination = defaultLink(card.destination);
  return (
    <form
      className="handoff-report"
      onChange={() => confirm(false)}
      onSubmit={(event) => {
        event.preventDefault();
        if (!goal) return;
        if (!confirmed) {
          confirm(true);
          return;
        }
        const fields = new FormData(event.currentTarget);
        const permalink = String(fields.get("permalink")).trim();
        void save("handoffs-report", {
          id: card.id,
          revision: String(card.revision),
          objective: goal.id,
          confirm: "posted",
          ...(permalink && permalink !== destination ? { permalink } : {}),
          text: String(fields.get("text")),
          note: String(fields.get("note")),
        });
      }}
    >
      <p>
        {t(
          "Record a post you already published. This sends an internal update only.",
        )}
      </p>
      {linked ? (
        <strong>{linked.title}</strong>
      ) : (
        <label>
          {t("Objective")}
          <select
            required
            value={objective}
            onChange={(event) => setObjective(event.target.value)}
          >
            <option value="">—</option>
            {active.map((g) => (
              <option key={g.id} value={g.id}>
                {g.title}
              </option>
            ))}
          </select>
        </label>
      )}
      <label>
        {t("Public link to your post or reply (optional)")}
        <input
          type="url"
          pattern="https://.+"
          maxLength={2048}
          name="permalink"
          defaultValue={destination}
          placeholder={destination || "https://"}
        />
      </label>
      {destination && (
        <small>{t("Leave blank to use the saved destination.")}</small>
      )}
      <label>
        {t("Exact text you posted")}
        <textarea
          required
          rows={5}
          name="text"
          defaultValue={card.text}
          maxLength={16384}
        />
      </label>
      <label>
        {t("Note for the team")}
        <textarea rows={2} name="note" maxLength={400} />
      </label>
      {goal && (
        <small>
          {t("Notify team")} · {recipients.join(", ")}
        </small>
      )}
      <div className="actions">
        <button type="submit" className="primary" disabled={!goal}>
          <Send />
          {t(confirmed ? "Confirm and notify team" : "Review report")}
        </button>
        {confirmed && (
          <button type="button" onClick={() => confirm(false)}>
            {t("Cancel")}
          </button>
        )}
      </div>
    </form>
  );
}
