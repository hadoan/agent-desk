import { useState } from "react";
import { Copy, ChevronLeft, ChevronRight, GripVertical } from "lucide-react";
import { useRead, type Save } from "./api";
import type { HandoffCard } from "./generated";
import { Alert, Badge } from "./ui";
import { useStamp, useText } from "./i18n";
import { HandoffLinks, PostedHandoff, ReportPost } from "./HandoffPost";
import "./Handoffs.css";

const states = ["pending", "hold", "ready", "skipped"];
const label = (state: string) =>
  state === "ready" ? "Ready for review" : state || "All statuses";

function Source({ workspace, card }: { workspace: string; card: HandoffCard }) {
  const t = useText();
  const { data, error, isPending } = useRead(workspace, [
    "state",
    { view: "run", record: card.run },
  ]);
  if (isPending) return <p role="status">{t("Loading…")}</p>;
  if (error) return <Alert error={error} />;
  const run = data?.runs.find((r) => r.id === card.run);
  if (!run) return <p>{t("No results")}</p>;
  return (
    <>
      {card.fingerprint && card.fingerprint !== run.fingerprint && (
        <p role="alert">
          {t("Source changed since this handoff was created.")}
        </p>
      )}
      <p>
        {t("Destination")} · {run.destination}
      </p>
      <pre>{run.text}</pre>
    </>
  );
}

function Review({
  workspace,
  card,
  composer,
  save,
  edit,
  change,
}: {
  workspace: string;
  card: HandoffCard;
  composer?: string;
  save: Save;
  edit?: HandoffCard;
  change: (draft?: HandoffCard) => void;
}) {
  const t = useText();
  const stamp = useStamp();
  const draft = edit ?? card;
  const stale = draft.revision !== card.revision;
  const [copied, report] = useState("");
  const [expanded, expand] = useState(false);
  const [reporting, setReporting] = useState(false);
  const [dropFailed, setDropFailed] = useState(false);
  const { title, destination, reference, text, reason, status } = draft;
  const needsNote = status === "hold" || status === "skipped";
  const update = (
    name: "title" | "destination" | "reference" | "text" | "reason",
    value: string,
  ) => {
    report("");
    change({
      ...draft,
      [name]: value,
      status: status === card.status ? "pending" : status,
    });
  };
  return (
    <article className="handoff-card">
      <header>
        <span>
          {card.agent || t("Manual")} · {stamp(card.updated)} · v{card.revision}
        </span>
        <Badge>{label(card.status)}</Badge>
      </header>
      {!edit && (
        <HandoffLinks card={card} workspace={workspace} composer={composer} />
      )}
      {!stale && text.trim() && card.status !== "skipped" && (
        <div className="handoff-transfer">
          <span
            className="draft-grip"
            draggable="true"
            onDragStart={(event) => {
              setDropFailed(false);
              event.dataTransfer.clearData();
              event.dataTransfer.setData("text/plain", text);
              event.dataTransfer.effectAllowed = "copyMove";
            }}
            onDragEnd={(event) =>
              setDropFailed(event.dataTransfer.dropEffect === "none")
            }
          >
            <GripVertical aria-hidden="true" />
            {t("Drag draft")}
          </span>
          <small>
            {t(
              dropFailed
                ? "Drop cancelled. Use the copy option if the editor blocks drops."
                : "Drop into an open reply box to insert the text. Review before posting.",
            )}
          </small>
        </div>
      )}
      {!edit && card.status !== "skipped" && (
        <details onToggle={(event) => setReporting(event.currentTarget.open)}>
          <summary>{t("I posted this")}</summary>
          {reporting && (
            <ReportPost card={card} workspace={workspace} save={save} />
          )}
        </details>
      )}
      {stale && (
        <p role="alert">
          {t("A newer revision exists. Copy your edits before reloading.")}
        </p>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (stale) return;
          void save("handoffs-update", {
            id: card.id,
            revision: String(card.revision),
            title,
            destination,
            reference,
            text,
            reason,
            status,
          });
        }}
      >
        <div>
          <label>
            {t("Title")}
            <input
              value={title}
              required
              maxLength={256}
              onChange={(e) => update("title", e.target.value)}
            />
          </label>
          <label>
            {t("Draft text")}
            <textarea
              value={text}
              required
              rows={7}
              maxLength={16384}
              onChange={(e) => update("text", e.target.value)}
            />
          </label>
          <div className="actions">
            <button
              type="button"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(text);
                  report("Copied");
                } catch {
                  report("Copy manually");
                }
              }}
            >
              <Copy />
              {t("Copy draft")}
            </button>
            <span role="status">{copied && t(copied)}</span>
          </div>
        </div>
        <div>
          <label>
            {t("Destination")}
            <input
              value={destination}
              maxLength={2048}
              required={status === "ready"}
              onChange={(e) => update("destination", e.target.value)}
            />
          </label>
          <label>
            {t("Reference")}
            <input
              value={reference}
              maxLength={2048}
              onChange={(e) => update("reference", e.target.value)}
            />
          </label>
          <label>
            {t("Review note")}
            <textarea
              rows={3}
              value={reason}
              maxLength={2048}
              required={needsNote}
              onChange={(e) => update("reason", e.target.value)}
            />
          </label>
          <label>
            {t("Status")}
            <select
              value={status}
              onChange={(e) => change({ ...draft, status: e.target.value })}
            >
              {states.map((s) => (
                <option value={s} key={s}>
                  {t(label(s))}
                </option>
              ))}
            </select>
          </label>
          {needsNote && !reason.trim() && (
            <small>
              {t("Review notes are required for held or skipped drafts.")}
            </small>
          )}
          <button
            className="primary"
            disabled={
              !edit ||
              stale ||
              !title.trim() ||
              !text.trim() ||
              (needsNote && !reason.trim()) ||
              (status === "ready" && !destination.trim())
            }
          >
            {t("Save handoff")}
          </button>
          {edit && (
            <button type="button" onClick={() => change()}>
              {t("Discard edits")}
            </button>
          )}
        </div>
      </form>
      {card.run && (
        <details onToggle={(event) => expand(event.currentTarget.open)}>
          <summary>
            {t("Source run")} · {card.run}
          </summary>
          {expanded && <Source workspace={workspace} card={card} />}
        </details>
      )}
    </article>
  );
}

export function Handoffs({
  focus,
  workspace,
  save,
}: {
  workspace: string;
  save: Save;
  focus?: string;
}) {
  const t = useText();
  const [single, select] = useState(focus);
  const [filter, choose] = useState("");
  const [offset, move] = useState(0);
  const [edits, setEdits] = useState<Record<string, HandoffCard | undefined>>(
    {},
  );
  const { data, error, isPending } = useRead(workspace, [
    "handoffs-list",
    {
      ...(single && { id: single }),
      ...(filter && { status: filter }),
      offset: String(offset),
    },
  ]);
  // An IPC failure leaves the user's copy intact. Clear it only after the
  // refreshed queue acknowledges those exact fields at a newer revision.
  const acknowledged = data?.items.filter((card) => {
    const draft = edits[card.id];
    return (
      draft &&
      card.revision > draft.revision &&
      draft.text === card.text &&
      draft.title === card.title &&
      draft.reference === card.reference &&
      draft.destination === card.destination &&
      draft.status === card.status &&
      draft.reason === card.reason
    );
  });
  if (acknowledged?.length) {
    const remaining = { ...edits };
    for (const card of acknowledged) delete remaining[card.id];
    setEdits(remaining);
  }
  return (
    <div className="handoff-queue">
      <p>{t("Editing a handoff never sends or approves the original.")}</p>
      <div className="actions">
        {["", ...states, "posted"].map((state) => (
          <button
            key={state}
            aria-pressed={!single && filter === state}
            onClick={() => {
              select(undefined);
              choose(state);
              move(0);
            }}
          >
            {t(label(state))}
          </button>
        ))}
        {data && <strong>{data.total}</strong>}
      </div>
      <Alert error={error} />
      {isPending && <p role="status">{t("Loading…")}</p>}
      {data && !data.items.length && (
        <p>
          {t(
            filter || offset
              ? "No results"
              : "Add a successful run from Activity or write a draft here.",
          )}
        </p>
      )}
      {data?.items.map((card) => {
        if (card.posted)
          return (
            <PostedHandoff key={card.id} workspace={workspace} card={card} />
          );
        const review = (
          <Review
            key={card.id}
            workspace={workspace}
            card={card}
            composer={data.composers?.[card.id]}
            save={save}
            edit={edits[card.id]}
            change={(next) =>
              setEdits((current) => ({ ...current, [card.id]: next }))
            }
          />
        );
        return card.status === "skipped" ? (
          <details key={card.id}>
            <summary>
              {card.title} · {card.reason}
            </summary>
            {review}
          </details>
        ) : (
          review
        );
      })}
      {data && (offset > 0 || data.total > data.items.length) && (
        <div className="actions">
          <button
            disabled={!offset}
            onClick={() => move(Math.max(0, offset - 20))}
          >
            <ChevronLeft />
            {t("Previous page")}
          </button>
          <button
            disabled={offset + data.items.length >= data.total}
            onClick={() => move(offset + data.items.length)}
          >
            {t("Next page")}
            <ChevronRight />
          </button>
        </div>
      )}
    </div>
  );
}
