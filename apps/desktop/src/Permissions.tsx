import { useState } from "react";
import { Card } from "./ui";
import { useText } from "./i18n";
import type { Save, Snapshot } from "./api";
type Restriction = { scope: string; id: string; capability: string };
type Policy = {
  restrictions: Restriction[];
  capabilities: string[];
  version: number;
};
export function Permissions({ s, save }: { s: Snapshot; save: Save }) {
  const t = useText();
  const policy = (s as Snapshot & { policy?: Policy }).policy;
  const [scope, setScope] = useState("workspace");
  const [selected, select] = useState("");
  if (!policy) return null;
  const ids =
    scope === "workspace"
      ? ["*"]
      : scope === "agent"
        ? s.agents.filter((a) => a.kind === "agent").map((a) => a.id)
        : scope === "task"
          ? s.tasks.map((a) => a.id)
          : Array.from(new Set(s.skills.map((x) => x.id)));
  const id = ids.includes(selected) ? selected : ids[0];
  return (
    <Card title="Permissions">
      <p>
        {t(
          "Restrictions apply together. Allowing one scope cannot override another.",
        )}
      </p>
      <div className="actions">
        <label>
          {t("Scope")}
          <select
            aria-label={t("Scope")}
            value={scope}
            onChange={(e) => {
              setScope(e.target.value);
              select("");
            }}
          >
            {["workspace", "agent", "task", "skill"].map((x) => (
              <option key={x} value={x}>
                {t(x[0].toUpperCase() + x.slice(1))}
              </option>
            ))}
          </select>
        </label>
        {scope !== "workspace" && (
          <label>
            ID
            <select
              aria-label="ID"
              value={id ?? ""}
              onChange={(e) => select(e.target.value)}
            >
              {ids.map((x) => (
                <option key={x}>{x}</option>
              ))}
            </select>
          </label>
        )}
      </div>
      {id &&
        policy.capabilities.map((capability) => {
          const denied = policy.restrictions.some(
            (x) =>
              x.scope === scope && x.id === id && x.capability === capability,
          );
          return (
            <label className="check" key={capability}>
              <input
                type="checkbox"
                checked={!denied}
                onChange={() =>
                  void save("permission", {
                    scope,
                    id,
                    capability,
                    allow: String(denied),
                    version: String(policy.version),
                  })
                }
              />
              {t(capability)}
            </label>
          );
        })}
      {policy.restrictions.map((r) => (
        <small key={JSON.stringify(r)}>
          {t(r.scope[0].toUpperCase() + r.scope.slice(1))} · {r.id} ·{" "}
          {t(r.capability)} · {t("disabled")}
        </small>
      ))}
    </Card>
  );
}
