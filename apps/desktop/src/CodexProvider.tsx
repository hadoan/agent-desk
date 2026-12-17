import { useId, useState } from "react";
import { CheckCircle2, Copy, RefreshCw, Terminal } from "lucide-react";
import { call, entries, type Save, type Snapshot } from "./api";
import type { CodexStatus, Connection } from "./generated";
import { useText } from "./i18n";
import { Alert } from "./ui";
import { Submit } from "./Editor";
import "./CodexProvider.css";

type Props = { workspace: string; s: Snapshot; save: Save };
const executable = /^[a-f0-9]{64}$/;
const modelName = /^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/;
export const validModel = (model: string) =>
  !model || (modelName.test(model) && !/^sk-/i.test(model));

// Probing invokes the installed CLI. Avoid background queries, refetches,
// and cached authentication across workspaces or editor sessions.
export function useCodexCheck(workspace: string) {
  const [status, set] = useState<CodexStatus>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState<unknown>();
  const [launched, markLaunched] = useState(false);
  async function check() {
    if (busy) return;
    wait(true);
    markLaunched(false);
    set(undefined);
    fail(undefined);
    try {
      const current = await call(workspace, "codex-status", {});
      if (
        current.available &&
        (!current.path || !executable.test(current.sha256))
      )
        throw Error("Invalid SHA-256. Check the digest before saving.");
      set(current);
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  async function login() {
    if (!status?.available || status.authenticated || busy || launched) return;
    wait(true);
    fail(undefined);
    try {
      await call(workspace, "codex-login", {
        sha256: status.sha256,
        confirm: "sign-in",
      });
      markLaunched(true);
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  const pin =
    status?.available && status.authenticated ? status.sha256 : undefined;
  return { status, pin, busy, error, check, login, launched };
}

function Login({ command }: { command: string }) {
  const t = useText();
  const [message, show] = useState("");
  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      show("Command copied");
    } catch {
      show("Select the command above and copy it manually.");
    }
  }
  return (
    <details className="codex-login">
      <summary>{t("Sign in manually with PowerShell")}</summary>
      <p>
        {t(
          "Review the command, run it in PowerShell, choose ChatGPT sign-in, then check again.",
        )}
      </p>
      <pre dir="ltr">{command}</pre>
      <button type="button" onClick={copy}>
        <Copy aria-hidden />
        {t("Copy sign-in command")}
      </button>
      <small role="status">{t(message)}</small>
    </details>
  );
}

export function CodexCheck({
  probe,
}: {
  probe: ReturnType<typeof useCodexCheck>;
}) {
  const t = useText();
  const { status, pin, busy, error, check, login, launched } = probe;
  return (
    <div className="codex-check">
      <div className="actions">
        <span className="codex-state" data-ready={!!pin} role="status">
          {pin && <CheckCircle2 aria-hidden />}
          {t(
            busy
              ? "Checking Codex…"
              : !status
                ? "Not checked"
                : !status.available
                  ? "CLI unavailable"
                  : pin
                    ? "Signed in with ChatGPT"
                    : "Sign-in required",
          )}
        </span>
        <button type="button" disabled={busy} onClick={check}>
          <RefreshCw aria-hidden />
          {t(status ? "Check again" : "Check Codex CLI")}
        </button>
      </div>
      <Alert error={error} />
      {!status && (
        <small>
          {t(
            "Checks the installed CLI and its sign-in status. No task is sent.",
          )}
        </small>
      )}
      {status && !status.available && (
        <p>
          {t(
            "The Microsoft Store version of Codex is required. Install it, then check again.",
          )}
        </p>
      )}
      {status?.available && (
        <>
          <dl className="codex-facts">
            <dt>{t("Version")}</dt>
            <dd>{status.version || t("Unknown")}</dd>
            <dt>{t("Path")}</dt>
            <dd dir="ltr">
              <code>{status.path}</code>
            </dd>
            <dt>{t("Executable SHA-256")}</dt>
            <dd dir="ltr">
              <code>{status.sha256}</code>
            </dd>
          </dl>
          {!pin && (
            <>
              {launched ? (
                <p role="status">
                  {t(
                    "Complete sign-in in your browser, then select Check again.",
                  )}
                </p>
              ) : (
                <>
                  <p>
                    {t("Opens Codex and your browser to sign in with ChatGPT.")}
                  </p>
                  <button
                    type="button"
                    className="primary"
                    disabled={busy}
                    onClick={login}
                  >
                    {t("Sign in with ChatGPT")}
                  </button>
                </>
              )}
              {status.login_command && <Login command={status.login_command} />}
            </>
          )}
        </>
      )}
    </div>
  );
}

export function CodexModel({
  model,
  change,
}: {
  model: string;
  change: (value: string) => void;
}) {
  const t = useText();
  const help = useId();
  return (
    <div className="wide">
      <label>
        {t("Codex model")}
        <input
          value={model}
          placeholder={t("CLI default")}
          maxLength={64}
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          aria-invalid={!validModel(model)}
          aria-describedby={help}
          onChange={(e) => change(e.target.value)}
        />
      </label>
      <small id={help}>
        {t(
          "Leave blank for the CLI default. Enter a model ID only, never an API key.",
        )}
      </small>
      {!validModel(model) && (
        <p role="alert">
          {t(
            "Start with a letter or digit. Only letters, digits, dots, underscores and hyphens are allowed.",
          )}
        </p>
      )}
    </div>
  );
}

function Assignment({
  agent,
  current,
  pin,
  save,
}: {
  agent: string;
  current?: Connection;
  pin?: string;
  save: Save;
}) {
  const t = useText();
  const [model, change] = useState(
    current?.provider === "codex" && current.model !== "default"
      ? current.model
      : "",
  );
  const ready = !!agent && !!pin && validModel(model);
  return (
    <Submit
      key={pin}
      save={save}
      disabled={!ready}
      confirm
      label="Review connection"
      command={() => [
        "codex-connect",
        { agent, model: model || "default", sha256: pin! },
      ]}
    >
      <CodexModel {...{ model, change }} />
      {current && (
        <small className="wide">
          {t(
            "Saving replaces this agent’s connection and clears its scheduled module grants.",
          )}
        </small>
      )}
      {pin && current?.sha256 && pin !== current.sha256 && (
        <p className="wide warn">
          {t(
            "The executable has changed. Check the new path and hash before reconnecting.",
          )}
        </p>
      )}
      {!pin && (
        <small className="wide">
          {t("Check your ChatGPT sign-in to enable connection.")}
        </small>
      )}
    </Submit>
  );
}

export function CodexProvider({ workspace, s, save }: Props) {
  const t = useText();
  const probe = useCodexCheck(workspace);
  const [choice, select] = useState("");
  const agents = s.agents.filter(
    (a) => a.kind === "agent" && a.status === "active",
  );
  const agent = agents.find((a) => a.id === choice);
  const current = agent && s.connections[agent.id];
  const connected = entries(s.connections).filter(
    ([, c]) => c.provider === "codex",
  );
  return (
    <section className="card codex-provider">
      <header>
        <h2>{t("AI Providers")}</h2>
      </header>
      <div className="codex-columns">
        <div>
          <h3>
            <Terminal aria-hidden />
            {t("Codex CLI · ChatGPT")}
          </h3>
          <p>
            {t(
              "Use the official local Codex CLI with ChatGPT sign-in. Agent Desk does not use API keys or API billing for this connection.",
            )}
          </p>
          <CodexCheck probe={probe} />
        </div>
        <div>
          <h3>{t("Assign Codex to an agent")}</h3>
          <p>
            {t(
              "Each send needs your approval and uses your ChatGPT plan limits. Scheduled runs are unavailable.",
            )}
          </p>
          {agents.length ? (
            <>
              <label>
                {t("Codex agent")}
                <select
                  value={agent?.id ?? ""}
                  onChange={(e) => select(e.target.value)}
                >
                  <option value="">{t("Choose an active agent")}</option>
                  {agents.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name} · {a.id}
                    </option>
                  ))}
                </select>
              </label>
              <Assignment
                key={JSON.stringify([
                  agent?.id,
                  agent?.runtime,
                  current?.revision,
                ])}
                agent={agent?.id ?? ""}
                current={current}
                pin={probe.pin}
                save={save}
              />
            </>
          ) : (
            <p>{t("Create or activate an agent in Agents first.")}</p>
          )}
        </div>
      </div>
      {connected.length > 0 && (
        <>
          <h3>{t("Agents using Codex")}</h3>
          {connected.map(([id, c]) => (
            <div
              className="codex-assigned"
              key={JSON.stringify([id, c.revision])}
            >
              <div>
                <strong>{id}</strong> ·{" "}
                {c.model === "default" ? t("CLI default") : c.model}
                {c.sha256 && (
                  <small>
                    <code dir="ltr">{c.sha256}</code>
                  </small>
                )}
              </div>
              <details>
                <summary>
                  {t("Disconnect")} · {id}
                </summary>
                <p>
                  {t(
                    "This cancels active work and returns the agent to Manual. You stay signed in to Codex CLI.",
                  )}
                </p>
                <Submit
                  command={() => ["disconnect", { agent: id }]}
                  save={save}
                  confirm
                  label="Disconnect"
                />
              </details>
            </div>
          ))}
          <small>
            {t(
              "After Run now, open the run in Activity to preview the request and approve one send.",
            )}
          </small>
        </>
      )}
    </section>
  );
}
