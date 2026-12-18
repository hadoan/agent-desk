import { useContext, useEffect, useRef, useState } from "react";
import type { Responses } from "./generated";
import { call, entries, type Save, type Snapshot } from "./api";
import { Card, Field, Json, Alert } from "./ui";
import { Submit } from "./Editor";
import { Mcp } from "./Mcp";
import { Locale, useText } from "./i18n";
import type { Run, Schedule } from "./generated";
type Props = { s: Snapshot; workspace: string; save: Save };
import { costFor } from "./usage";

const providers = [
  "claude",
  "anthropic",
  "wasm-v1",
  "native-v1",
  "ollama",
  "lm-studio",
  "llama-cpp",
  "vllm",
] as const;
const labels: Record<string, string> = {
  codex: "Codex CLI · ChatGPT",
  anthropic: "Claude API · Anthropic",
  claude: "Claude Code",
  "native-v1": "Windows AppContainer · stdio v1",
  "wasm-v1": "Restricted local module · WebAssembly v1",
  ollama: "Ollama · 127.0.0.1:11434",
  "llama-cpp": "llama.cpp · 127.0.0.1:8080",
  vllm: "vLLM · 127.0.0.1:8000",
  "lm-studio": "LM Studio · 127.0.0.1:1234",
};
const billWarning =
  "A local service may relay requests remotely. Processing location and billing are unknown.";
const apiWarning =
  "Anthropic receives the full input and bills your API account separately. Up to 1024 output tokens. The final cost is unknown.";
function Guidance({ provider }: { provider: string }) {
  const t = useText();
  if (provider === "native-v1")
    return (
      <>
        <p>
          {t(
            "Pin the SHA-256 of a reviewed Windows stdio v1 executable. Place the file in the data folder under Diagnostics.",
          )}
        </p>
        <small>
          {t(
            "No network capabilities or child processes. Windows resources and private package storage may be available.",
          )}
        </small>
        <p className="warn">
          {t("Supervised runs only. Charges are unknown. See docs/native.md.")}
        </p>
      </>
    );
  if (provider === "wasm-v1")
    return (
      <>
        <p>
          {t(
            "Pin the reviewed module’s lowercase SHA-256. Select its .wasm file for each authorization. No filesystem, network or tool access.",
          )}
        </p>
        <small>
          {t("No provider fee")} ·{" "}
          {t("Run once or approve one scheduled start.")}
        </small>
      </>
    );
  return <p className="warn">{t(billWarning)}</p>;
}
function Configure({
  provider,
  s,
  workspace,
  save,
}: Props & { provider: string }) {
  const t = useText();
  const native = provider === "native-v1";
  const claude = provider === "claude";
  const api = provider === "anthropic" || claude;
  const isolated = native || provider === "wasm-v1";
  const [agent, select] = useState("");
  const [model, change] = useState(claude ? "opus" : "");
  const [auth, setAuth] = useState("sign-in");
  const account = claude && auth === "sign-in";
  const [models, set] = useState<string[]>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState<unknown>();
  const agents = s.agents.filter(
    (a) =>
      a.kind === "agent" &&
      (a.runtime === "manual" || (claude && a.runtime === "codex")) &&
      a.status === "active",
  );
  const selected = agents.some((a) => a.id === agent) ? agent : "";
  const validPin = /^[0-9a-f]{64}$/.test(model);
  async function discover() {
    if (isolated || api || busy) return;
    wait(true);
    fail(undefined);
    set(undefined);
    try {
      const result = await call(workspace, "provider-models", {
        provider,
        confirm: provider,
      });
      set([...new Set(result.models)]);
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  return (
    <>
      {account ? (
        <>
          <p className="warn">{t("Claude Code uses your Claude account sign-in and plan limits. Each send requires approval.")}</p>
          <p>{t("Connecting switches the agent to supervised Claude Code. Sign in once with Open Claude Code before the first send.")}</p>
        </>
      ) : api ? (
        <>
          <p className="warn">{t(claude ? "Claude Code uses Anthropic API billing. Each send requires approval." : apiWarning)}</p>
          <p>
            {t(
              "In Windows Credential Manager, add a generic credential with this address and your Anthropic API key as the password.",
            )}
          </p>
          <code>{`AgentDesk/anthropic/${workspace}`}</code>
          <p>
            {t(
              claude ? "Connecting switches the agent to supervised Claude Code. Confirm only after setting a spending limit in the Anthropic Console." : "Use a Manual agent. Confirm only after setting a spending limit in the Anthropic Console.",
            )}
          </p>
        </>
      ) : (
        <Guidance provider={provider} />
      )}
      {!agents.length ? (
        <p>{t("Create or activate a Manual agent to connect a provider.")}</p>
      ) : (
        <>
          {!isolated && !api && (
            <>
              <button type="button" disabled={busy} onClick={discover}>
                {t(busy ? "Loading…" : "List models")}
              </button>
              <small>
                {t(
                  "Listing contacts only the selected service. Select or enter a model ID.",
                )}
              </small>
              {models && (
                <p role="status">
                  {t("Models found")} · {models.length}
                </p>
              )}
              <Alert error={error} />
            </>
          )}
          <Submit
            command={(pick) => [
              "connect",
              {
                ...pick("agent", "model"),
                ...(claude ? { ...pick("path", "sha256", "effort"), auth } : {}),
                provider,
                confirm: claude
                  ? "claude-code"
                  : api
                    ? "paid-api-limit"
                  : native
                    ? "pin-native"
                    : isolated
                      ? "pin-local"
                      : "unknown-destination",
              },
            ]}
            confirm
            save={save}
            label="Review connection"
          >
            <label>
              {t("Agent")} *
              <select
                name="agent"
                value={selected}
                onChange={(e) => select(e.target.value)}
                required
              >
                <option value="">—</option>
                {agents.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name} · {a.id}
                  </option>
                ))}
              </select>
            </label>
            <label className="wide">
              {t(
                native
                  ? "Executable SHA-256"
                  : isolated
                    ? "Module SHA-256"
                    : "Model",
              )}{" "}
              *
              <input
                name="model"
                autoComplete="off"
                autoCapitalize="off"
                spellCheck={false}
                value={model}
                pattern={isolated ? "[0-9a-f]{64}" : undefined}
                aria-invalid={isolated && !!model && !validPin}
                list={isolated || api ? undefined : "local-model-ids"}
                onChange={(e) => change(e.target.value)}
                required
                aria-describedby="provider-hint"
              />
            </label>
            {claude && (
              <>
                <label>
                  {t("Sign-in method")}
                  <select value={auth} onChange={(e) => setAuth(e.target.value)}>
                    <option value="sign-in">{t("Claude account")}</option>
                    <option value="api-key">{t("Anthropic API key")}</option>
                  </select>
                </label>
                <Field name="path" label="Claude Code executable path" required />
                <Field name="sha256" label="Executable SHA-256" required />
                <label>
                  {t("Effort")}
                  <select name="effort" defaultValue="high">
                    {["low", "medium", "high", "max"].map((level) => <option key={level}>{level}</option>)}
                  </select>
                </label>
              </>
            )}
            {!isolated && models && (
              <datalist id="local-model-ids">
                {models.map((m) => (
                  <option key={m} value={m} />
                ))}
              </datalist>
            )}
            <small className="wide" id="provider-hint">
              {t(
                isolated
                  ? "Enter exactly 64 lowercase hexadecimal characters."
                  : "Enter the model ID only. Never enter an API key.",
              )}
            </small>
            {isolated && model && !validPin && (
              <p role="alert" className="wide">
                {t("Invalid SHA-256. Check the digest before saving.")}
              </p>
            )}
            {native && (
              <div className="wide">
                <small>{t("Required filename")}</small>
                <code>
                  native-{workspace}-{validPin ? model : "SHA256"}.exe
                </code>
              </div>
            )}
            {selected && s.connections?.[selected] && (
              <p className="warn wide">
                {t(
                  "Saving replaces this agent’s connection and clears its scheduled module grants.",
                )}
              </p>
            )}
            <small className="wide">
              {t(
                "Saving does not start a provider. Review each run separately.",
              )}
            </small>
          </Submit>
        </>
      )}
    </>
  );
}
export function ClaudeLauncher({
  workspace,
  agent,
}: {
  workspace: string;
  agent: string;
}) {
  const t = useText();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>();
  async function launch() {
    if (busy) return;
    setBusy(true);
    setError(undefined);
    try {
      await call(workspace, "claude-launch", { agent });
    } catch (issue) {
      setError(issue);
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <button
        type="button"
        aria-label={`${t("Open Claude Code")} · ${agent}`}
        disabled={busy}
        onClick={launch}
      >
        {t("Open Claude Code")}
      </button>
      <Alert error={error} />
    </>
  );
}

export function Connections({ s, workspace, save }: Props) {
  const t = useText();
  const [provider, select] = useState("");
  return (
    <Card title="Connections">
      <p>
        {t(
          "Local providers use Manual agents. For Codex CLI, open AI Providers.",
        )}
      </p>
      <label>
        {t("Runtime")}
        <select value={provider} onChange={(e) => select(e.target.value)}>
          <option value="">{t("Choose a provider")}</option>
          {providers.map((x) => (
            <option key={x} value={x}>
              {t(labels[x])}
            </option>
          ))}
        </select>
      </label>
      {provider && (
        <Configure
          key={JSON.stringify([workspace, provider])}
          {...{ s, workspace, save, provider }}
        />
      )}
      {entries(s.connections).some(([, binding]) => binding.provider === "claude") && (
        <p>{t("Open Claude Code and sign in in the terminal with your Claude account. The launcher sends no task input.")}</p>
      )}
      {entries(s.connections)
        .filter(([, c]) => c.provider !== "codex")
        .map(([agent, c]) => (
          <div key={agent} className="block">
            <strong>
              {agent} · {t(labels[c.provider] ?? c.provider)}
            </strong>
            <small>
              {c.model}
              {c.effort && ` · ${c.effort}`}
              {c.auth === "sign-in" && ` · ${t("Claude account")}`}
            </small>
            <p>{costFor(t, c.provider)}</p>
            {c.provider === "claude" &&
              s.agents.some((a) => a.id === agent && a.status === "active") && (
                <ClaudeLauncher key={c.revision} {...{ workspace, agent }} />
              )}
            <details>
              <summary>
                {t("Disconnect")} · {agent}
              </summary>
              <p>
                {t(
                  "Disconnecting cancels active supervised work and removes scheduled module grants.",
                )}
              </p>
              <Submit
                command={() => ["disconnect", { agent }]}
                save={save}
                label="Disconnect"
                confirm
              />
            </details>
          </div>
        ))}
      <LocalSlots {...{ s, workspace, save }} />
      <Mcp {...{ s, workspace }} />
      <details>
        <summary>{t("Identify CLI executable")}</summary>
        <small>
          {t(
            "This check identifies the executable only. Set up Codex in AI Providers.",
          )}
        </small>
        <Submit
          command={(pick) => ["identify-cli", pick("provider", "path")]}
          save={save}
          label="Preview"
        >
          <Field
            name="provider"
            label="Runtime"
            options={["codex", "claude", "gemini"]}
            required
          />
          <Field name="path" label="Path" required />
        </Submit>
      </details>
    </Card>
  );
}
function ModulePicker({
  pin,
  children,
}: {
  pin: string;
  children: (bytes: string) => React.ReactNode;
}) {
  const t = useText();
  const seq = useRef(0);
  const [bytes, set] = useState("");
  const [error, fail] = useState<unknown>();
  return (
    <>
      <label>
        {t("Reviewed .wasm module · 60 KiB maximum")}
        <input
          type="file"
          accept=".wasm"
          onChange={async (e) => {
            const key = ++seq.current;
            const file = e.target.files?.[0];
            set("");
            fail(undefined);
            if (!file) return;
            try {
              if (!file.size || file.size > 61440)
                throw Error(t("Choose a module of 1–61440 bytes"));
              const hex = (buf: ArrayBuffer) =>
                Array.from(new Uint8Array(buf), (n) =>
                  n.toString(16).padStart(2, "0"),
                ).join("");
              const data = await file.arrayBuffer();
              const digest = hex(await crypto.subtle.digest("SHA-256", data));
              if (digest !== pin)
                throw Error(t("Module differs from the approved SHA-256"));
              if (seq.current === key) set(hex(data));
            } catch (e) {
              if (seq.current === key) fail(String(e));
            }
          }}
        />
      </label>
      <Alert error={error} />
      {bytes && children(bytes)}
    </>
  );
}
type SlotPreview = Responses["local-slot-preview"];

function SlotTime({ seconds }: { seconds: number }) {
  const locale = useContext(Locale);
  const date = new Date(seconds * 1000);
  if (!Number.isFinite(date.getTime())) return <>—</>;
  return (
    <time dateTime={date.toISOString()}>
      {date.toLocaleString(locale)} · {date.toISOString()}
    </time>
  );
}

function SlotPlan({ plan }: { plan: SlotPreview }) {
  const t = useText();
  const { input, ...metadata } = plan;
  return (
    <>
      <p>
        {t("Due")} · <SlotTime seconds={plan.due} />
      </p>
      <small>
        {t("Expires")} · <SlotTime seconds={Number(plan.expires)} />
      </small>
      <p>{t("Input")}</p>
      <Json value={input} />
      <details open>
        <summary>{t("Exact plan")}</summary>
        <Json value={metadata} />
      </details>
    </>
  );
}

function SlotAuthorization({
  schedule,
  model,
  workspace,
  save,
}: { schedule: Schedule; model: string } & Pick<Props, "workspace" | "save">) {
  const t = useText();
  const [preview, set] = useState<SlotPreview>();
  const [error, fail] = useState<unknown>();
  const [busy, wait] = useState(false);
  const { id, task, agent } = schedule;
  const expiry = preview
    ? Math.min(preview.due, Number(preview.expires)) * 1000
    : 0;
  useEffect(() => {
    if (!preview) return;
    const timer = setTimeout(
      () => {
        set(undefined);
        fail("Preview expired. Preview the next start again.");
      },
      Math.min(2147483647, Math.max(0, expiry - Date.now())),
    );
    return () => clearTimeout(timer);
  }, [preview, expiry]);
  async function inspect() {
    wait(true);
    fail(undefined);
    set(undefined);
    try {
      const plan = await call(workspace, "local-slot-preview", {
        id,
      });
      if (
        plan.agent !== agent ||
        plan.task !== task ||
        plan.model !== model ||
        typeof plan.fingerprint !== "string" ||
        !plan.fingerprint ||
        (plan.provider !== undefined && plan.provider !== "wasm-v1") ||
        (plan.runs !== undefined && plan.runs !== 1) ||
        (plan.tools !== undefined &&
          (!Array.isArray(plan.tools) || plan.tools.length !== 0)) ||
        typeof plan.input !== "string" ||
        typeof plan.expires !== "string" ||
        !Number.isSafeInteger(plan.due) ||
        !Number.isSafeInteger(Number(plan.expires)) ||
        !Number.isFinite(new Date(plan.due * 1000).getTime())
      )
        throw Error(
          t("Schedule or connection changed. Refresh before approving."),
        );
      if (Math.min(plan.due, Number(plan.expires)) * 1000 <= Date.now())
        throw Error(t("Preview expired. Preview the next start again."));
      set(plan);
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  const grant: Save = async (...command) => {
    if (busy || !preview) return;
    set(undefined);
    if (Date.now() >= expiry) {
      fail("Preview expired. Preview the next start again.");
      return;
    }
    wait(true);
    try {
      await save(...command);
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  };
  return (
    <div className="block">
      <strong>
        {id} · {agent} · {task}
      </strong>
      <small>
        {schedule.rule} · {schedule.time} · {schedule.zone} · v
        {schedule.revision}
      </small>
      <div className="actions">
        <button disabled={busy} onClick={inspect}>
          {t(busy ? "Loading…" : "Preview next start")}
        </button>
      </div>
      <Alert error={error} />
      {preview && (
        <>
          <SlotPlan plan={preview} />
          <p className="warn">
            {t(
              "The approved module can run unattended once at this time. Later starts require a new grant.",
            )}
          </p>
          <ModulePicker key={preview.fingerprint} pin={preview.model}>
            {(module) => (
              <Submit
                command={() => [
                  "local-slot-grant",
                  {
                    id,
                    module,
                    fingerprint: preview.fingerprint,
                    expires: preview.expires,
                    confirm: "allow-next-slot",
                  },
                ]}
                label="Allow next start only"
                save={grant}
                confirm
              />
            )}
          </ModulePicker>
        </>
      )}
    </div>
  );
}

function LocalSlots({ s, workspace, save }: Props) {
  const t = useText();
  const grants = entries(s.localGrants);
  const agents = new Set(
    s.agents
      .filter(
        (a) =>
          a.kind === "agent" &&
          a.runtime === "manual" &&
          a.status === "active" &&
          s.connections?.[a.id]?.provider === "wasm-v1",
      )
      .map((a) => a.id),
  );
  const eligible = (s.schedules ?? []).filter(
    (row) =>
      !s.paused &&
      row.enabled &&
      row.task.trim() &&
      agents.has(row.agent) &&
      !Object.hasOwn(s.localGrants ?? {}, row.id),
  );
  if (agents.size === 0 && !grants.length) return null;
  return (
    <section className="block">
      <h3>{t("One-time scheduled modules")}</h3>
      <small>
        {t(
          "Enable a schedule with an explicit task for a Manual agent connected to a restricted local module.",
        )}
      </small>
      {s.paused && <p className="warn">{t("Paused")}</p>}
      {grants.map(([id, g]) => (
        <div className="block" key={id}>
          <strong>
            {t("Authorized once")} · {id} · {g.agent}
          </strong>
          <p>
            <SlotTime seconds={g.due} />
          </p>
          <small>
            {t("Module SHA-256")} · {g.model}
          </small>
          <div className="actions">
            <button onClick={() => save("local-slot-revoke", { id })}>
              {t("Revoke")}
            </button>
          </div>
        </div>
      ))}
      {eligible.map((schedule) => {
        const connection = s.connections?.[schedule.agent];
        if (!connection) return null;
        return (
          <SlotAuthorization
            key={JSON.stringify([workspace, schedule, connection])}
            {...{ workspace, schedule, model: connection.model, save }}
          />
        );
      })}
    </section>
  );
}
type DraftPreview = Responses["supervised-preview"];
function Approval({
  workspace,
  save,
  r,
  provider,
  model,
}: {
  workspace: string;
  save: Save;
  r: Run;
  provider: string;
  model: string;
}) {
  const t = useText();
  const [preview, set] = useState<DraftPreview>();
  const [error, fail] = useState<unknown>();
  const [busy, wait] = useState(false);
  const expired = "Preview expired. Review the current input again.";
  useEffect(() => {
    if (!preview) return;
    const timeout = setTimeout(
      () => {
        set(undefined);
        fail(expired);
      },
      Math.min(
        2147483647,
        Math.max(0, Number(preview.expires) * 1000 - Date.now()),
      ),
    );
    return () => clearTimeout(timeout);
  }, [preview]);
  async function inspect() {
    if (busy) return;
    wait(true);
    fail(undefined);
    set(undefined);
    try {
      const plan = await call(workspace, "supervised-preview", {
        id: r.id,
      });
      if (
        plan.provider !== provider ||
        plan.model !== model ||
        plan.input !== r.input ||
        (provider === "codex" && (!plan.processing || !plan.isolation)) ||
        !plan.destination ||
        !plan.fingerprint ||
        !Array.isArray(plan.tools) ||
        plan.tools.length ||
        !Object.hasOwn(labels, provider)
      )
        throw Error(
          t("Schedule or connection changed. Refresh before approving."),
        );
      if (
        !Number.isSafeInteger(Number(plan.expires)) ||
        Number(plan.expires) * 1000 <= Date.now()
      )
        throw Error(t(expired));
      set(plan);
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  const send: Save = async (...command) => {
    if (!preview || busy) return;
    set(undefined);
    if (Number(preview.expires) * 1000 <= Date.now()) {
      fail(expired);
      return;
    }
    wait(true);
    try {
      await save(...command);
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  };
  const codex = provider === "codex",
    native = provider === "native-v1",
    wasm = provider === "wasm-v1";
  const decision = (module?: string) =>
    preview && (
      <Submit
        command={() => [
          "supervise",
          {
            id: r.id,
            fingerprint: preview.fingerprint,
            expires: preview.expires,
            confirm: "send-once",
            ...(module ? { module } : {}),
          },
        ]}
        save={send}
        confirm
        label={native || wasm ? "Run once locally" : "Send once"}
      />
    );
  return (
    <details open={codex}>
      <summary>
        {t(codex ? "Review Codex request" : "Supervised drafting")}
      </summary>
      <p>{t(labels[provider] ?? provider)}</p>
      {codex && (
        <p>
          {t(
            "Preview the exact input before sending it to Codex through your ChatGPT account.",
          )}
        </p>
      )}
      <button onClick={inspect} disabled={busy}>
        {t(busy ? "Loading…" : codex ? "Preview Codex request" : "Preview")}
      </button>
      <Alert error={error} />
      {preview && (
        <>
          <dl className="facts">
            <dt>{t("Destination")}</dt>
            <dd>{t(preview.destination)}</dd>
            <dt>
              {t(
                native
                  ? "Executable SHA-256"
                  : wasm
                    ? "Module SHA-256"
                    : "Model",
              )}
            </dt>
            <dd>
              {codex && preview.model === "default"
                ? t("CLI default")
                : preview.model}
              {preview.effort && ` · ${preview.effort}`}
            </dd>
            {codex && (
              <>
                <dt>{t("Processing")}</dt>
                <dd>{t(preview.processing)}</dd>
                <dt>{t("Isolation")}</dt>
                <dd>{t(preview.isolation)}</dd>
              </>
            )}
            <dt>{t(codex ? "Usage" : "Provider fee")}</dt>
            <dd>
              {t(
                codex
                  ? "ChatGPT plan usage. Limits or credits may apply."
                  : wasm && preview.cost === "no provider fee"
                    ? "No provider fee"
                    : "Unknown",
              )}
            </dd>
            <dt>{t("Tool access")}</dt>
            <dd>{t("No tools")}</dd>
            <dt>{t("Expires")}</dt>
            <dd>
              <SlotTime seconds={Number(preview.expires)} />
            </dd>
          </dl>
          <p>{t("Input")}</p>
          <Json value={preview.input} />
          <small>{preview.fingerprint}</small>
          {codex ? (
            <p className="warn">
              {t(
                "Sending shares this input with Codex for one draft. No agent tools are granted. Review the result separately.",
              )}
            </p>
          ) : native ? (
            <p className="warn">
              {t(
                "Run the pinned executable once. No network capabilities or child processes. Windows resources and private package storage may be available.",
              )}
            </p>
          ) : wasm ? (
            <p>
              {t(
                "The module cannot access files, the network, processes or environment variables.",
              )}
            </p>
          ) : (
            <p className="warn">
              {t(provider === "anthropic" ? apiWarning : billWarning)}
            </p>
          )}
          {wasm ? (
            <ModulePicker key={preview.fingerprint} pin={preview.model}>
              {(module) => decision(module)}
            </ModulePicker>
          ) : (
            decision()
          )}
        </>
      )}
    </details>
  );
}
// Preserve the diagnostic code that follows a Windows or provider error.
// The evidence panel below still shows the original transmission.
function outcomeLabel(t: (source: string) => string, outcome: string) {
  const suffix = outcome.match(/ \((?:[\da-f]+|Some\(\d+\)|None)\)$/i)?.[0];
  return suffix ? t(outcome.slice(0, -suffix.length)) + suffix : t(outcome);
}

export function Supervise({ s, workspace, save, r }: { r: Run } & Props) {
  const t = useText();
  const tx = s.transmissions?.[r.id];
  if (tx)
    return (
      <details open>
        <summary>{t("Supervised drafting")}</summary>
        <dl className="facts">
          <dt>{t("Runtime")}</dt>
          <dd>{t(labels[tx.provider] ?? tx.provider)}</dd>
          <dt>{t("Destination")}</dt>
          <dd>{t(tx.destination)}</dd>
          <dt>{t(tx.provider === "codex" ? "Usage" : "Provider fee")}</dt>
          <dd>
            {t(
              tx.provider === "codex"
                ? "ChatGPT plan limits apply"
                : tx.provider === "wasm-v1"
                  ? "No provider fee"
                  : "Unknown",
            )}
          </dd>
          <dt>{t("Received bytes")}</dt>
          <dd>{tx.received_bytes ?? t("Unknown")}</dd>
          <dt>{t("Status")}</dt>
          <dd>{outcomeLabel(t, tx.outcome)}</dd>
        </dl>
        <details>
          <summary>{t("Evidence")}</summary>
          <Json value={tx} />
        </details>
      </details>
    );
  const connection = s.connections?.[r.agent];
  if (r.status === "manual" && r.runtime === "codex") {
    if (connection?.provider !== "codex" || !connection.sha256)
      return (
        <p className="warn" role="alert">
          {t(
            "Codex is not connected. Reconnect in Settings → AI Providers and prepare a new run.",
          )}
        </p>
      );
    if (s.paused)
      return (
        <p className="warn">
          {t("Resume this workspace before sending a Codex request.")}
        </p>
      );
  }
  if (connection?.provider === "codex" && r.runtime !== "codex") return null;
  if (!connection || r.status !== "manual" || s.paused) return null;
  if (
    !("configured" in s.spend) ||
    (s.spend.configured && connection.provider !== "wasm-v1")
  )
    return (
      <p className="warn">
        {t(
          connection.provider === "codex"
            ? "A spending limit blocks Codex because ChatGPT credits may be used and the cost is unknown."
            : "A spending limit blocks this unpriced provider.",
        )}
      </p>
    );
  return (
    <Approval
      key={JSON.stringify([workspace, connection, r.id])}
      {...{
        workspace,
        save,
        r,
        provider: connection.provider,
        model: connection.model,
      }}
    />
  );
}
