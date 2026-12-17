import { useCallback, useEffect, useId, useRef, useState } from "react";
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

// Remember only the local check opt-in and a short login deadline. A saved
// marker never grants access. Every ready state comes from the current CLI.
export function useCodexCheck(workspace: string) {
  const marker = "codex-check:" + workspace;
  const [status, set] = useState<CodexStatus>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState<unknown>();
  const [until, setUntil] = useState(() => {
    const saved = Number(sessionStorage.getItem(marker));
    return saved > Date.now() ? saved : 0;
  });
  const pending = useRef(false);
  const checking = useCallback(async () => {
    const current = await call(workspace, "codex-status", {});
    if (
      current.available &&
      (!current.path || !executable.test(current.sha256))
    )
      throw Error("Invalid SHA-256. Check the digest before saving.");
    set(current);
    if (current.authenticated || !current.available) {
      setUntil(0);
      sessionStorage.setItem(marker, "0");
    }
  }, [workspace, marker]);

  const check = useCallback(
    async (background = false) => {
      if (pending.current) return;
      pending.current = true;
      if (!background) {
        wait(true);
        set(undefined);
      }
      fail(undefined);
      try {
        await checking();
      } catch (e) {
        set(undefined);
        fail(e);
      } finally {
        pending.current = false;
        if (!background) wait(false);
      }
    },
    [checking],
  );

  const watch = useCallback(() => {
    const deadline = Date.now() + 300_000;
    sessionStorage.setItem(marker, String(deadline));
    setUntil(deadline);
  }, [marker]);

  const stop = useCallback(() => {
    sessionStorage.setItem(marker, "0");
    setUntil(0);
  }, [marker]);
  useEffect(() => {
    if (!until) return;
    let timer: number;
    let stopped = false;
    async function refresh() {
      if (stopped || Date.now() >= until) return;
      await check(true);
    }
    async function poll() {
      if (stopped || Date.now() >= until) return;
      await refresh();
      // Checking the CLI verifies its executable. Back off while the user
      // is in the browser, and never overlap checks on focus and timeout.
      if (!stopped) timer = window.setTimeout(poll, 8000);
    }
    timer = window.setTimeout(poll, 2500);
    const timeout = window.setTimeout(stop, Math.max(0, until - Date.now()));
    const visible = () => {
      if (!document.hidden) void refresh();
    };
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", visible);
    return () => {
      stopped = true;
      window.clearTimeout(timer);
      window.clearTimeout(timeout);
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [until, stop, check]);

  async function login() {
    if (!status?.available || status.authenticated || pending.current || until)
      return;
    pending.current = true;
    wait(true);
    fail(undefined);
    try {
      await call(workspace, "codex-login", {
        sha256: status.sha256,
        confirm: "sign-in",
      });
      watch();
    } catch (e) {
      fail(e);
    } finally {
      pending.current = false;
      wait(false);
    }
  }
  async function logout() {
    if (!status?.authenticated || pending.current) return;
    pending.current = true;
    wait(true);
    fail(undefined);
    set(undefined);
    try {
      await call(workspace, "codex-logout", {
        sha256: status.sha256,
        confirm: "sign-out",
      });
      await checking();
    } catch (e) {
      // The command may have completed even if IPC failed. Do not retain
      // an old approval or report success without a fresh status.
      await checking().catch(() => set(undefined));
      fail(e);
    } finally {
      pending.current = false;
      wait(false);
    }
  }
  const pin =
    status?.available && status.authenticated ? status.sha256 : undefined;
  return {
    status,
    pin,
    busy,
    error,
    check,
    login,
    logout,
    watch,
    stop,
    launched: !!until,
    marker,
  };
}

function Login({ command, watch }: { command: string; watch: () => void }) {
  const t = useText();
  const [message, show] = useState("");
  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      watch();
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
          "Copy the command and run it in PowerShell to sign in with ChatGPT.",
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
  const {
    status,
    pin,
    busy,
    error,
    check,
    login,
    logout,
    watch,
    stop,
    launched,
    marker,
  } = probe;
  const [confirming, confirm] = useState(false);
  useEffect(() => {
    if (sessionStorage.getItem(marker) === null) return;
    const timer = window.setTimeout(() => void check(), 0);
    return () => window.clearTimeout(timer);
  }, [marker, check]);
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
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            confirm(false);
            void check();
          }}
        >
          <RefreshCw aria-hidden />
          {t(status ? "Check again" : "Check Codex CLI")}
        </button>
      </div>
      {pin && !confirming && (
        <button type="button" onClick={() => confirm(true)}>
          {t("Sign out")}
        </button>
      )}
      {pin && confirming && (
        <div className="block">
          <p>
            {t(
              "Sign out of ChatGPT for all agents in this workspace? Agent and model choices will be kept.",
            )}
          </p>
          <div className="actions">
            <button type="button" onClick={() => confirm(false)}>
              {t("Cancel")}
            </button>
            <button
              type="button"
              onClick={() => {
                confirm(false);
                void logout();
              }}
            >
              {t("Confirm sign out")}
            </button>
          </div>
        </div>
      )}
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
                <>
                  <p role="status">
                    {t(
                      "Complete sign-in in your browser. Agent Desk will check automatically.",
                    )}
                  </p>
                  <button type="button" onClick={stop}>
                    {t("Stop checking")}
                  </button>
                </>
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
              {status.login_command && (
                <Login command={status.login_command} watch={watch} />
              )}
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
