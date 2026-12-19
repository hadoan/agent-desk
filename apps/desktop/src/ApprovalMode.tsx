import { useState } from "react";
import { Card } from "./ui";
import { Submit } from "./Editor";
import { useText } from "./i18n";
import type { Save, Snapshot } from "./api";
import type { ApprovalMode as Mode } from "./generated";

// Ordered from strict to relaxed, matching the engine.
const modes: [Mode, string, string][] = [
  ["manual", "Manual", "Ask before each start, send and draft approval."],
  [
    "plan",
    "Plan",
    "Review the plan once. The request is then sent without another click. You still approve the draft.",
  ],
  [
    "auto",
    "Auto",
    "Start, send and approve drafts without asking. Limits and restrictions still apply.",
  ],
];

export function ApprovalMode({ s, save }: { s: Snapshot; save: Save }) {
  const t = useText();
  const { policy } = s;
  const [choice, choose] = useState<Mode>();
  if (!policy) return null;
  const current = policy.mode;
  const picked = choice ?? current;
  const rank = (mode: Mode) => modes.findIndex(([id]) => id === mode);
  const relaxing = rank(picked) > rank(current);
  return (
    <Card title="Approval mode">
      <p>
        {t(
          "Applies to runs you start from now on. Publishing, external writes, skill and provider trust and workflow gates always ask.",
        )}
      </p>
      <Submit
        label="Change mode"
        confirm={relaxing}
        disabled={picked === current}
        save={async (...command) => {
          await save(...command);
          choose(undefined);
        }}
        command={() => [
          "approval-mode",
          {
            mode: picked,
            version: String(policy.version),
            ...(relaxing ? { confirm: picked } : {}),
          },
        ]}
      >
        <div role="radiogroup" aria-label={t("Approval mode")}>
          {modes.map(([id, name, detail]) => (
            <label className="check" key={id}>
              <input
                type="radio"
                name="approval-mode"
                checked={picked === id}
                onChange={() => choose(id)}
              />
              <span>
                <strong>{t(name)}</strong>
                {id === current && " · " + t("current")}
                <br />
                <small>{t(detail)}</small>
              </span>
            </label>
          ))}
        </div>
      </Submit>
    </Card>
  );
}
