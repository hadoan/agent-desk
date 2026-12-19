import { useContext, useState } from "react";
import type { DraftDecision, Run } from "./generated";
import { Locale, useStamp, useText } from "./i18n";
import { useRead } from "./api";
import { Alert } from "./ui";

const words = {
  "Draft history": ["Entwurfsverlauf", "Lịch sử bản nháp"],
  "Compare with": ["Vergleichen mit", "So sánh với"],
  "Earlier draft": ["Früherer Entwurf", "Bản nháp trước"],
  "Current draft": ["Aktueller Entwurf", "Bản nháp hiện tại"],
  "Last recorded decision": [
    "Zuletzt erfasste Entscheidung",
    "Quyết định được ghi nhận gần nhất",
  ],
  "Edited by": ["Bearbeitet von", "Người chỉnh sửa"],
  "No earlier drafts recorded.": [
    "Keine früheren Entwürfe gespeichert.",
    "Chưa ghi nhận bản nháp trước đó.",
  ],
  "Review status before the edit": [
    "Prüfstatus vor der Änderung",
    "Trạng thái duyệt trước khi sửa",
  ],
  "Up to eight earlier drafts. Removed text is struck through and additions are underlined.":
    [
      "Bis zu acht frühere Entwürfe. Entfernter Text ist durchgestrichen, hinzugefügter Text unterstrichen.",
      "Tối đa tám bản nháp trước đó. Phần đã xóa được gạch ngang và phần thêm mới được gạch chân.",
    ],
  "Loading draft history…": [
    "Entwurfsverlauf wird geladen…",
    "Đang tải lịch sử bản nháp…",
  ],
  "Refresh the draft to see its history.": [
    "Aktualisiere den Entwurf, um seinen Verlauf zu sehen.",
    "Làm mới bản nháp để xem lịch sử.",
  ],
};
function useLabels() {
  const language = useContext(Locale);
  return (key: keyof typeof words) =>
    language === "en" ? key : words[key][language === "de" ? 0 : 1];
}

// Bound work for long drafts. Compare Unicode code points and show the
// entire differing span, including unchanged context between separate edits.
function Change({ before, after }: { before: string; after: string }) {
  const a = Array.from(before),
    b = Array.from(after);
  let start = 0,
    end = 0;
  while (start < a.length && a[start] === b[start]) start++;
  while (
    end < Math.min(a.length, b.length) - start &&
    a[a.length - end - 1] === b[b.length - end - 1]
  )
    end++;
  const t = useLabels();
  const left = a.slice(0, start).join(""),
    right = a.slice(a.length - end).join("");
  return (
    <>
      <small>{t("Earlier draft")}</small>
      <pre>
        {left}
        <del>{a.slice(start, a.length - end).join("")}</del>
        {right}
      </pre>
      <small>{t("Current draft")}</small>
      <pre>
        {left}
        <ins>{b.slice(start, b.length - end).join("")}</ins>
        {right}
      </pre>
    </>
  );
}

function Review({ review }: { review: DraftDecision }) {
  const stamp = useStamp(),
    text = useText(),
    t = useLabels();
  return (
    <p>
      {t("Last recorded decision")} · {text(review.decision)} ·{" "}
      <bdi>
        {review.actor === "mode:auto"
          ? text("Approval mode") + " · " + text("Auto")
          : review.actor}
      </bdi>{" "}
      · {stamp(review.at)}
    </p>
  );
}

type Props = { workspace: string; run: Run };
function Evidence({ workspace, run }: Props) {
  const { id, fingerprint } = run;
  const { data, error, isFetching } = useRead(workspace, [
    "draft-history",
    { id, fingerprint },
  ]);
  const [selected, select] = useState(0);
  const t = useLabels(),
    text = useText(),
    stamp = useStamp();
  if (error) return <Alert error={error} />;
  if (!data || isFetching)
    return <p role="status">{t("Loading draft history…")}</p>;
  if (data.id !== id || data.fingerprint !== fingerprint)
    return <p role="alert">{t("Refresh the draft to see its history.")}</p>;
  const revisions = [...data.revisions].reverse();
  const old = revisions[selected] ?? revisions[0];
  return (
    <>
      {data.review && <Review review={data.review} />}
      {!old ? (
        <p>{t("No earlier drafts recorded.")}</p>
      ) : (
        <>
          <label>
            {t("Compare with")}
            <select
              value={selected}
              onChange={(e) => select(Number(e.target.value))}
            >
              {revisions.map((revision, i) => (
                <option key={revision.fingerprint} value={i}>
                  #{revisions.length - i} · {stamp(revision.edited_at)} ·{" "}
                  {revision.fingerprint.slice(0, 12)}
                </option>
              ))}
            </select>
          </label>
          <p>
            {t("Edited by")} <bdi>{old.editor}</bdi> · {stamp(old.edited_at)}
          </p>
          <p>
            {t("Review status before the edit")} · {text(old.decision)}
          </p>
          {old.review && <Review review={old.review} />}
          <small>{old.fingerprint}</small>
          <p>
            {t(
              "Up to eight earlier drafts. Removed text is struck through and additions are underlined.",
            )}
          </p>
          <h4>{text("Destination")}</h4>
          <Change before={old.destination} after={run.destination} />
          <h4>{text("Result")}</h4>
          <Change before={old.text} after={run.text} />
        </>
      )}
    </>
  );
}

export function DraftHistory(props: Props) {
  const [open, setOpen] = useState(false);
  const t = useLabels();
  return (
    <details onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>{t("Draft history")}</summary>
      {open && <Evidence {...props} />}
    </details>
  );
}
