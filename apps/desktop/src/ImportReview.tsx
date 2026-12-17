import type { Template } from "./generated";
import { useText } from "./i18n";

// Keep untrusted template text out of the query cache and local preferences.
export function ImportReview({ value }: { value: Template }) {
  const t = useText();
  const {
    agents,
    schedules,
    skills,
    workflows = [],
    restrictions = [],
  } = value;
  const labels = {
    manual: t("manual"),
    task_done: t("Task completed"),
    approved_run: t("Draft approved"),
    collect: t("Collect evidence"),
  };
  return (
    <section className="card" aria-label={t("Template review")}>
      <h2>{t("Template review")}</h2>
      <p role="status">
        {t(
          "No access is granted. Schedules start disabled and workflows start as drafts.",
        )}
      </p>
      <details>
        <summary>
          {t("Organization")} · {agents.length}
        </summary>
        {agents.map((a) => (
          <p key={a.id}>
            <strong>
              <bdi>{a.id}</bdi> · <bdi>{a.role}</bdi>
            </strong>
            {" · "}
            {a.kind === "human" ? t("human") : t("Agent")}
            {" · "}
            {t("Manager")} · <bdi>{a.manager}</bdi>
            {a.skill && (
              <>
                {" "}
                · {t("Skills")} · <bdi>{a.skills?.join(", ") ?? a.skill}</bdi>
              </>
            )}
            {a.department && (
              <>
                <br />
                <bdi>{a.department}</bdi>
              </>
            )}
            {a.goal && (
              <>
                <br />
                <bdi>{a.goal}</bdi>
              </>
            )}
          </p>
        ))}
      </details>
      <details>
        <summary>
          {t("Skills")} · {skills.length}
        </summary>
        <p>{skills.join(" · ")}</p>
      </details>
      <details>
        <summary>
          {t("Schedules")} · {schedules.length}
        </summary>
        {schedules.map((s) => (
          <p key={s.id}>
            {s.agent} · {s.time} · {s.zone} · {s.rule}
          </p>
        ))}
      </details>
      <details>
        <summary>
          {t("Workflows")} · {workflows.length}
        </summary>
        {workflows.map((f) => (
          <div key={f.id}>
            <strong>
              <bdi>{f.name}</bdi>
            </strong>
            <ol>
              {f.steps.map((s) => (
                <li key={s.id}>
                  <bdi>{s.id}</bdi> · <bdi>{s.title}</bdi> ·{" "}
                  <bdi>{s.actor}</bdi> ·{" "}
                  {s.gate ? t("Human review") : labels[s.automation]}
                  {!!s.after.length && (
                    <>
                      {" "}
                      · {t("After")} · {s.after.join(", ")} · {t(s.when)}
                    </>
                  )}
                </li>
              ))}
            </ol>
          </div>
        ))}
      </details>
      <details open={restrictions.length > 0}>
        <summary>
          {t("Denied capabilities")} · {restrictions.length}
        </summary>
        {restrictions.map((r) => (
          <p key={JSON.stringify([r.scope, r.id, r.capability])}>
            {r.scope === "workspace"
              ? t("Workspace")
              : r.scope === "agent"
                ? t("Agent")
                : t("Skill")}{" "}
            · <bdi>{r.id}</bdi> · {t(r.capability)}
          </p>
        ))}
      </details>
    </section>
  );
}
