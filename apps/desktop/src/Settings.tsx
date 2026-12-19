import { useContext, useId, useState } from "react";
import { description, homepage, repository } from "../package.json";
import { useRead, values, type Save, type Snapshot } from "./api";
import { Alert, Badge, Card, Field } from "./ui";
import { Locale, useText } from "./i18n";
import type { Open } from "./navigation";
import { Submit } from "./Editor";
import { Appearance } from "./Preferences";
import { Permissions } from "./Permissions";
import { ApprovalMode } from "./ApprovalMode";
import { Connections } from "./Connections";
import { CodexProvider } from "./CodexProvider";
import { Spending } from "./Spending";
import { UsageReport } from "./UsageReport";
import { Engineering } from "./Engineering";
import { Team } from "./Team";
import { BrowserProfiles } from "./Browser";
import { Handbook } from "./Handbook";

const exportText = {
  "Optional template content": [
    "Optionale Vorlageninhalte",
    "Nội dung mẫu tùy chọn",
  ],
  "Include workflow drafts": [
    "Arbeitsabläufe als Entwürfe einschließen",
    "Kèm bản nháp quy trình",
  ],
  "Workflow and step names are replaced. Task and run links and all evidence are removed. Choose new tasks and runs before creating a workflow from a draft.":
    [
      "Die Namen der Arbeitsabläufe und Schritte werden ersetzt. Verknüpfungen mit Aufgaben und Läufen sowie alle Nachweise werden entfernt. Wählen Sie neue Aufgaben und Läufe, bevor Sie aus einem Entwurf einen Arbeitsablauf erstellen.",
      "Tên quy trình và các bước sẽ được thay thế. Mọi liên kết đến nhiệm vụ, lần chạy và mọi bằng chứng sẽ bị xóa. Chọn nhiệm vụ và lần chạy mới trước khi tạo quy trình từ bản nháp.",
    ],
  "Include portable restrictions": [
    "Übertragbare Einschränkungen einschließen",
    "Kèm các hạn chế có thể chuyển sang không gian khác",
  ],
  "Only workspace, agent and built-in skill restrictions can be exported. Task or custom skill restrictions block this option. Templates never grant permissions.":
    [
      "Nur Einschränkungen für den Arbeitsbereich, Agenten und integrierte Fähigkeiten lassen sich exportieren. Einschränkungen für Aufgaben oder eigene Fähigkeiten verhindern diesen Export. Vorlagen erteilen keine Berechtigungen.",
      "Chỉ có thể xuất hạn chế cho không gian làm việc, tác nhân và kỹ năng tích hợp. Hạn chế cho nhiệm vụ hoặc kỹ năng tùy chỉnh sẽ chặn tùy chọn này. Mẫu không cấp quyền.",
    ],
};

function TemplateExport({ save }: { save: Save }) {
  const language = useContext(Locale);
  const common = useText();
  const t = (key: keyof typeof exportText) =>
    language === "en" ? key : exportText[key][language === "de" ? 0 : 1];
  const id = useId();
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const selected = new FormData(event.currentTarget);
        void save("export-template", {
          ...(selected.has("workflows") && { workflows: "true" }),
          ...(selected.has("restrictions") && { restrictions: "true" }),
        });
      }}
    >
      <fieldset>
        <legend>{t("Optional template content")}</legend>
        <label className="check">
          <input
            type="checkbox"
            name="workflows"
            aria-describedby={id + "-flows"}
          />
          {t("Include workflow drafts")}
        </label>
        <p id={id + "-flows"}>
          {t(
            "Workflow and step names are replaced. Task and run links and all evidence are removed. Choose new tasks and runs before creating a workflow from a draft.",
          )}
        </p>
        <label className="check">
          <input
            type="checkbox"
            name="restrictions"
            aria-describedby={id + "-restrictions"}
          />
          {t("Include portable restrictions")}
        </label>
        <p id={id + "-restrictions"}>
          {t(
            "Only workspace, agent and built-in skill restrictions can be exported. Task or custom skill restrictions block this option. Templates never grant permissions.",
          )}
        </p>
      </fieldset>
      <button type="submit">{common("Export template")}</button>
    </form>
  );
}

function RunLimit({ current }: { current: number }) {
  const t = useText();
  const [draft, setDraft] = useState<string>();
  // Follow other clients until edited. Rejoin the live value when a read
  // acknowledges this draft, even if a save completed during a refresh.
  if (draft !== undefined && Number(draft) === current) setDraft(undefined);
  return (
    <label>
      {t("Run limit")} *
      <input
        name="limit"
        type="number"
        min={1}
        max={4294967295}
        value={draft ?? String(current)}
        onChange={(e) => setDraft(e.currentTarget.value)}
        required
      />
    </label>
  );
}

export default function Settings({
  workspace,
  s,
  open,
  save,
}: {
  workspace: string;
  s: Snapshot;
  open: Open;
  save: Save;
}) {
  const t = useText();
  const health = useRead(workspace, ["doctor", {}]);
  const catalog = useRead(workspace, ["catalog", {}]);
  function jumpTo(key: string) {
    const el = document.getElementById("settings-" + key);
    el?.focus({ preventScroll: true });
    el?.scrollIntoView?.({ block: "start" });
  }
  const sections = [
    ["ai", "AI Providers"],
    ["usage", "AI usage and costs"],
    ["handbook", "Workspace handbook"],
    ["device", "Device"],
    ["team", "Team"],
    ["access", "Access and limits"],
    ["providers", "Connections"],
    ["browser", "Browser profiles"],
    ["git", "Git"],
    ["data", "Data and recovery"],
    ["runtimes", "Runtime"],
    ["about", "About Agent Desk"],
  ];
  return (
    <>
      <nav className="settings-nav" aria-label={t("Jump to settings")}>
        {sections.map(([key, label]) => (
          <button
            key={key}
            aria-controls={"settings-" + key}
            onClick={() => jumpTo(key)}
          >
            {t(label)}
          </button>
        ))}
      </nav>
      <div
        className="settings-section settings"
        tabIndex={-1}
        id="settings-ai"
        role="group"
        aria-label={t("AI Providers")}
      >
        <CodexProvider key={workspace} {...{ workspace, s, save }} />
        <button type="button" onClick={() => jumpTo("providers")}>
          {t(
            "Configure Claude API and local providers · Ollama, LM Studio, llama.cpp, vLLM",
          )}
        </button>
      </div>
      <UsageReport workspace={workspace} key={workspace} />
      <div className="columns settings">
        <div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-device"
            role="group"
            aria-label={t("Device")}
          >
            <Appearance />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-team"
            role="group"
            aria-label={t("Team")}
          >
            <Team workspace={workspace} />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-access"
            role="group"
            aria-label={t("Access and limits")}
          >
            <ApprovalMode s={s} save={save} />
            <Permissions s={s} save={save} />
            <Card title="Budget">
              <p>
                {t("Monthly runs")} · {s.used} / {s.limit} UTC
              </p>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void save("budget", values(e.currentTarget)("limit"));
                }}
              >
                <RunLimit key={workspace} current={s.limit} />
                <button>{t("Save")}</button>
              </form>
            </Card>
            <Spending s={s} save={save} />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-providers"
            role="group"
            aria-label={t("Connections")}
          >
            <Connections s={s} save={save} workspace={workspace} />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-browser"
            role="group"
            aria-label={t("Browser profiles")}
          >
            <BrowserProfiles key={workspace} workspace={workspace} />
          </div>
        </div>
        <div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-handbook"
            role="group"
            aria-label={t("Workspace handbook")}
          >
            <Handbook key={workspace} workspace={workspace} />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-data"
            role="group"
            aria-label={t("Data and recovery")}
          >
            <Card title="Diagnostics">
              <Alert error={health.error} />
              {health.isPending && <p role="status">{t("Loading…")}</p>}
              {health.data && (
                <dl className="facts">
                  <dt>{t("Version")}</dt>
                  <dd>{health.data.version}</dd>
                  <dt>{t("Data folder")}</dt>
                  <dd>{health.data.root}</dd>
                </dl>
              )}
              <p>
                {t("Backups contain workspace data. Store them privately.")}
              </p>
              <div className="actions">
                <button onClick={() => save("backup", {})}>
                  {t("Backup")}
                </button>
                <button
                  className="danger"
                  onClick={() => open({ kind: "emergency" })}
                >
                  {t("Emergency stop")}
                </button>
              </div>
            </Card>
            <Card title="Workspace">
              <TemplateExport key={workspace} save={save} />
              <details>
                <summary>{t("Restore backup")}</summary>
                <p>
                  {t(
                    "Restore replaces this workspace and pauses its runs. Type the workspace ID to confirm.",
                  )}
                </p>
                <Submit
                  command={(pick) => ["restore", pick("id", "confirm")]}
                  save={save}
                  label="Restore backup"
                  confirm
                >
                  <Field name="id" label="Backup ID" required />
                  <Field name="confirm" label="Workspace ID" required />
                </Submit>
              </details>
            </Card>
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-git"
            role="group"
            aria-label="Git"
          >
            <Card title="Git">
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void save("inspect", values(e.currentTarget)("path"));
                }}
              >
                <Field name="path" label="Repository folder" required />
                <button>{t("Preview")}</button>
              </form>
            </Card>
            <Engineering {...{ s, workspace, save }} />
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-runtimes"
            role="group"
            aria-label={t("Runtime")}
          >
            <Card title="Runtime">
              <Alert error={catalog.error} />
              {catalog.isPending && <p role="status">{t("Loading…")}</p>}
              {catalog.data?.map((item) => (
                <div key={item.id} className="block">
                  <strong>{t(item.label)}</strong> <Badge>{item.mode}</Badge>
                  <p>{t(item.detail)}</p>
                </div>
              ))}
            </Card>
          </div>
          <div
            className="settings-section"
            tabIndex={-1}
            id="settings-about"
            role="group"
            aria-label={t("About Agent Desk")}
          >
            <Card title="About Agent Desk">
              <p>{t(description)}</p>
              <dl className="project-info">
                <dt>{t("Website")}</dt>
                <dd>{homepage}</dd>
                <dt>GitHub</dt>
                <dd>{repository.url}</dd>
                <dt>CLI</dt>
                <dd>
                  <code>agentdesk</code>
                </dd>
                <dt>{t("License")}</dt>
                <dd>{t("Apache-2.0 (proposed)")}</dd>
              </dl>
              <p>{t("Agent Desk runs independently of Corely.")}</p>
            </Card>
          </div>
        </div>
      </div>
    </>
  );
}
