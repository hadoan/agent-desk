import { useContext, useEffect, useRef, useState } from "react";
import { call, type Save, type Snapshot } from "./api";
import { Card, Field, Json, Alert } from "./ui";
import { Submit } from "./Editor";
import { Mcp } from "./Mcp";
import { Locale, useText } from "./i18n";
import type { Run, Schedule } from "./generated";
type Props = { s: Snapshot; workspace: string; save: Save };
export function Connections({ s, workspace, save }: Props) {
  const t = useText();
  const [provider, select] = useState("ollama");
  const native = provider === "native-v1";
  const isolated = provider === "wasm-v1" || native;
  const [models, set] = useState<string[]>([]);
  const [error, fail] = useState<unknown>();
  const agents = s.agents.filter(
    (a) =>
      a.kind === "agent" && a.runtime === "manual" && a.status === "active",
  );
  async function discover() {
    try {
      fail(undefined);
      const result = await call<{ models: string[] }>(
        workspace,
        "provider-models",
        { provider, confirm: provider },
      );
      set(result.models);
    } catch (e) {
      fail(e);
    }
  }
  return (
    <Card title="Connections">
      <p>
        {t(
          "Only Manual agents can use supervised drafting. No automatic sends.",
        )}
      </p>
      {native ? (
        <p>
          Pin the SHA-256 of a reviewed stdio v1 executable provisioned in the
          private data directory. Windows only. See docs/native.md.
        </p>
      ) : isolated ? (
        <p>
          {t(
            "Pin the reviewed module’s lowercase SHA-256. Select its .wasm file for each authorization. No filesystem, network or tool access.",
          )}
        </p>
      ) : (
        <p className="warn">
          {t(
            "A local service may relay requests remotely. Processing location and billing are unknown.",
          )}
        </p>
      )}
      <div className="actions">
        <select
          aria-label={t("Runtime")}
          value={provider}
          onChange={(e) => {
            select(e.target.value);
            set([]);
          }}
        >
          <option value="wasm-v1">
            {t("Restricted local module · WebAssembly v1")}
          </option>
          <option value="native-v1">Windows AppContainer · stdio v1</option>
          <option value="ollama">Ollama · 127.0.0.1:11434</option>
          <option value="lm-studio">LM Studio · 127.0.0.1:1234</option>
        </select>
        {!isolated && <button onClick={discover}>{t("List models")}</button>}
      </div>
      <Alert error={error} />
      {models.length > 0 && <Json value={models} />}
      {agents.length > 0 && (
        <Submit
          key={provider}
          action="connect"
          confirm
          save={save}
          extra={{
            provider,
            confirm: native
              ? "pin-native"
              : isolated
                ? "pin-local"
                : "unknown-destination",
          }}
        >
          <Field
            label="Agent"
            name="agent"
            options={agents.map((a) => a.id)}
            required
          />
          <Field
            label={
              native
                ? "Executable SHA-256"
                : isolated
                  ? "Module SHA-256"
                  : "Model"
            }
            name="model"
            required
          />
        </Submit>
      )}
      {Object.entries(s.connections ?? {}).map(([agent, c]) => (
        <div key={agent} className="row">
          <span className="grow">
            {agent} · {c.provider} · {c.model}
          </span>
          <button onClick={() => save("disconnect", { agent })}>
            {t("Disconnect")}
          </button>
        </div>
      ))}
      <LocalSlots {...{ s, workspace, save }} />
      <Mcp {...{ s, workspace }} />
      <details>
        <summary>{t("Identify CLI executable")}</summary>
        <Submit action="identify-cli" save={save} label="Preview">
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
type SlotPreview = {
  input: string;
  provider?: string;
  tools?: string[];
  runs?: number;
  model: string;
  agent: string;
  task: string;
  due: number;
  fingerprint: string;
  expires: string;
};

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
      const plan = await call<SlotPreview>(workspace, "local-slot-preview", {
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
  const grant: Save = async (action, args) => {
    if (busy || !preview) return;
    set(undefined);
    if (Date.now() >= expiry) {
      fail("Preview expired. Preview the next start again.");
      return;
    }
    wait(true);
    try {
      await save(action, args);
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
                action="local-slot-grant"
                label="Allow next start only"
                save={grant}
                confirm
                extra={{
                  id,
                  module,
                  fingerprint: preview.fingerprint,
                  expires: preview.expires,
                  confirm: "allow-next-slot",
                }}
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
  const grants = Object.entries(s.localGrants ?? {});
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
export function Supervise({ s, workspace, save, r }: { r: Run } & Props) {
  const t = useText();
  const [preview, set] = useState<{
    fingerprint: string;
    expires: string;
    model: string;
    provider: string;
  }>();
  const [error, fail] = useState<unknown>();
  const transmission = s.transmissions?.[r.id];
  if (transmission)
    return (
      <details open>
        <summary>{t("Supervised drafting")}</summary>
        <Json value={transmission} />
      </details>
    );
  if (!s.connections?.[r.agent] || r.status !== "manual") return null;
  return (
    <details>
      <summary>{t("Supervised drafting")}</summary>
      <button
        onClick={async () => {
          try {
            fail(undefined);
            set(undefined);
            set(await call(workspace, "supervised-preview", { id: r.id }));
          } catch (e) {
            fail(e);
          }
        }}
      >
        {t("Preview")}
      </button>
      <Alert error={error} />
      {preview && (
        <>
          <Json value={preview} />
          {preview.provider === "native-v1" ? (
            <>
              <p>
                Run the pinned Windows executable once with this input. Only use
                a trusted provider. No network capabilities are granted.
              </p>
              <Submit
                key={preview.fingerprint}
                save={save}
                label="Run once locally"
                action="supervise"
                confirm
                extra={{
                  id: r.id,
                  fingerprint: preview.fingerprint,
                  expires: preview.expires,
                  confirm: "send-once",
                }}
              />
            </>
          ) : preview.provider === "wasm-v1" ? (
            <ModulePicker key={preview.fingerprint} pin={preview.model}>
              {(module) => (
                <Submit
                  save={save}
                  label="Run once locally"
                  action="supervise"
                  confirm
                  extra={{
                    id: r.id,
                    fingerprint: preview.fingerprint,
                    expires: preview.expires,
                    confirm: "send-once",
                    module,
                  }}
                />
              )}
            </ModulePicker>
          ) : (
            <>
              <p className="warn">
                {t(
                  "A local service may relay requests remotely. Processing location and billing are unknown.",
                )}
              </p>
              <Submit
                key={preview.fingerprint}
                save={save}
                label="Send once"
                action="supervise"
                confirm
                extra={{
                  id: r.id,
                  fingerprint: preview.fingerprint,
                  expires: preview.expires,
                  confirm: "send-once",
                }}
              />
            </>
          )}
        </>
      )}
    </details>
  );
}
export function Spending({ s, save }: Pick<Props, "s" | "save">) {
  const t = useText();
  return (
    <Card title="Spending limits">
      <p>
        {t(
          "Integer minor units. A configured limit blocks unpriced model calls.",
        )}
      </p>
      {s.spend?.configured && <Json value={s.spend} />}
      <Submit save={save} action="spend-config" confirm>
        <Field
          label="Currency"
          name="currency"
          options={["USD", "EUR", "GBP", "VND"]}
          required
        />
        <Field label="Monthly" name="monthly" kind="number" required />
        <Field label="Per run" name="per_run" kind="number" required />
        <Field
          label="Agent"
          name="agent"
          options={s.agents.filter((a) => a.kind === "agent").map((a) => a.id)}
        />
      </Submit>
    </Card>
  );
}
