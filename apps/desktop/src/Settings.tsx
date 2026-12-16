import { useRead, values, type Save, type Snapshot } from "./api";
import { Alert, Badge, Card, Field } from "./ui";
import { useText } from "./i18n";
import type { Open } from "./navigation";
import { Submit } from "./Editor";
import { Appearance } from "./Preferences";
import { Permissions } from "./Permissions";
import { Connections } from "./Connections";
import { Spending } from "./Spending";
import { Engineering } from "./Engineering";
import { Team } from "./Team";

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
  const sections = [
    ["device", "Device"],
    ["team", "Team"],
    ["access", "Access and limits"],
    ["providers", "Connections"],
    ["git", "Git"],
    ["data", "Data and recovery"],
    ["runtimes", "Runtime"],
  ];
  return (
    <>
      <nav className="settings-nav" aria-label={t("Jump to settings")}>
        {sections.map(([key, label]) => (
          <button
            key={key}
            aria-controls={"settings-" + key}
            onClick={() => {
              const el = document.getElementById("settings-" + key);
              el?.focus({ preventScroll: true });
              el?.scrollIntoView?.({ block: "start" });
            }}
          >
            {t(label)}
          </button>
        ))}
      </nav>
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
                <Field
                  name="limit"
                  kind="number"
                  label="Run limit"
                  value={s.limit}
                  required
                />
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
        </div>
        <div>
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
              <button onClick={() => save("export-template", {})}>
                {t("Export template")}
              </button>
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
        </div>
      </div>
    </>
  );
}
