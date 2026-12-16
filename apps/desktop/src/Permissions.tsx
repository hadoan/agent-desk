import { useState } from "react";
import { Card, OptionSelect } from "./ui";
import { Pagination, pageSize } from "./Pagination";
import { useText } from "./i18n";
import type { Save, Snapshot } from "./api";
export function Permissions({ s, save }: { s: Snapshot; save: Save }) {
  const t = useText();
  const { policy } = s;
  const [scope, setScope] = useState("workspace");
  const [selected, select] = useState("");
  if (!policy) return null;
  const options = (scope: string) =>
    scope === "workspace"
      ? ["*"]
      : scope === "agent"
        ? s.agents.filter((a) => a.kind === "agent").map((a) => a.id)
        : scope === "task"
          ? s.tasks.map((a) => a.id)
          : Array.from(new Set(s.skills.map((x) => x.id)));
  const ids = options(scope);
  const id =
    scope === "workspace" ? "*" : ids.includes(selected) ? selected : "";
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
              const choices = options(e.target.value);
              select(choices.length <= pageSize ? (choices[0] ?? "") : "");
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
          <OptionSelect
            key={scope}
            label="ID"
            value={id}
            options={ids}
            select={select}
            blank={ids.length > pageSize}
          />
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
      <Pagination label={t("Permissions")} total={policy.restrictions.length}>
        {(start, end) =>
          policy.restrictions.slice(start, end).map((r) => (
            <small key={JSON.stringify(r)}>
              {t(r.scope[0].toUpperCase() + r.scope.slice(1))} · {r.id} ·{" "}
              {t(r.capability)} · {t("disabled")}
            </small>
          ))
        }
      </Pagination>
    </Card>
  );
}
