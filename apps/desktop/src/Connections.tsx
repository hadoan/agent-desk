import { useState } from "react";
import { call, type Save, type Snapshot } from "./api";
import { Card, Field, Json, Alert } from "./ui";
import { Submit } from "./Editor";
import { useText } from "./i18n";
import type { Run } from "./generated";
type Props = { s: Snapshot; workspace: string; save: Save };
export function Connections({ s, workspace, save }: Props) {
  const t = useText();
  const [provider, select] = useState("ollama");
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
      <p className="warn">
        {t(
          "A local service may relay requests remotely. Processing location and billing are unknown.",
        )}
      </p>
      <div className="actions">
        <select
          aria-label={t("Runtime")}
          value={provider}
          onChange={(e) => {
            select(e.target.value);
            set([]);
          }}
        >
          <option value="ollama">Ollama · 127.0.0.1:11434</option>
          <option value="lm-studio">LM Studio · 127.0.0.1:1234</option>
        </select>
        <button onClick={discover}>{t("List models")}</button>
      </div>
      <Alert error={error} />
      {models.length > 0 && <Json value={models} />}
      {agents.length > 0 && (
        <Submit
          key={provider}
          action="connect"
          confirm
          save={save}
          extra={{ provider, confirm: "unknown-destination" }}
        >
          <Field
            label="Agent"
            name="agent"
            options={agents.map((a) => a.id)}
            required
          />
          <Field label="Model" name="model" required />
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
export function Supervise({ s, workspace, save, r }: { r: Run } & Props) {
  const t = useText();
  const [preview, set] = useState<{ fingerprint: string; expires: string }>();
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
