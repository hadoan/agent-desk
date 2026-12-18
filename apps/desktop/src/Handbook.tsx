import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { call, useRead } from "./api";
import { Alert, Card } from "./ui";
import { useText } from "./i18n";

// Agents read the headings as written, so the outline stays in English.
const outline = [
  "# About this workspace",
  "",
  "## Audience",
  "",
  "## Products and links",
  "",
  "## Voice and conventions",
  "",
  "## Who does what",
  "",
  "## Never do",
  "",
  "## Glossary",
  "",
].join("\n");

const problems: Record<string, string> = {
  too_large: "AGENTS.md is larger than the limit.",
  credential: "AGENTS.md appears to contain a credential.",
  not_text: "AGENTS.md is not plain UTF-8 text.",
  unreadable: "AGENTS.md cannot be read as an ordinary file.",
};

export function Handbook({ workspace }: { workspace: string }) {
  const t = useText();
  const client = useQueryClient();
  const book = useRead(workspace, ["handbook-show", {}]);
  // An edit keeps the digest it started from. A later refresh must never
  // attach a newer digest to text the owner has not compared with the file.
  const [draft, setDraft] = useState<{ text: string; digest: string }>();
  const [error, fail] = useState<unknown>();
  const [busy, wait] = useState(false);
  const [saved, done] = useState(false);
  const data = book.data;
  const text = draft?.text ?? data?.text ?? "";
  const size = new TextEncoder().encode(text).length;
  const limit = data?.limit ?? 8192;

  function edit(next: string) {
    if (!data) return;
    done(false);
    setDraft({ text: next, digest: draft?.digest ?? data.digest });
  }
  async function submit() {
    if (!draft) return;
    wait(true);
    fail(undefined);
    try {
      const next = draft.digest
        ? await call(workspace, "handbook-set", {
            text: draft.text,
            confirm: workspace,
            digest: draft.digest,
          })
        : await call(workspace, "handbook-set", {
            text: draft.text,
            confirm: workspace,
          });
      client.setQueryData([workspace, "handbook-show", {}], next);
      setDraft(undefined);
      done(true);
    } catch (reason) {
      fail(reason);
    } finally {
      wait(false);
    }
  }
  async function reload() {
    fail(undefined);
    done(false);
    setDraft(undefined);
    await book.refetch();
  }

  return (
    <Card title="Workspace handbook">
      <p>
        {t(
          "Background that every agent in this workspace receives with each run. It is context only and grants no permissions.",
        )}
      </p>
      <Alert error={book.error ?? error} />
      {book.isPending && <p role="status">{t("Loading…")}</p>}
      {data && (
        <>
          {data.problem && (
            <p role="alert" className="warn">
              {t(problems[data.problem] ?? problems.unreadable)}{" "}
              {t(
                "Agents cannot start runs until it is fixed. Saving here replaces the file and keeps the old one in the history folder.",
              )}
            </p>
          )}
          <label className="wide">
            {t("Handbook text")}
            <textarea
              rows={14}
              value={text}
              spellCheck
              onChange={(event) => edit(event.currentTarget.value)}
            />
          </label>
          <small>
            {t("Size in bytes")} · {size} / {limit}
          </small>
          <dl className="facts">
            <dt>{t("Local file")}</dt>
            <dd>{data.path}</dd>
          </dl>
          <div className="actions">
            <button
              type="button"
              className="primary"
              disabled={busy || !draft || size > limit}
              onClick={() => void submit()}
            >
              {t("Save")}
            </button>
            {!text && (
              <button type="button" onClick={() => edit(outline)}>
                {t("Insert outline")}
              </button>
            )}
            <button
              type="button"
              disabled={busy}
              onClick={() => void reload()}
            >
              {t("Reload from file")}
            </button>
          </div>
          {saved && <p role="status">{t("Saved")}</p>}
        </>
      )}
    </Card>
  );
}
