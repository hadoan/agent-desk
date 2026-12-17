import { useEffect, useState } from "react";
import { description } from "../package.json";
import { useQueryClient } from "@tanstack/react-query";
import {
  ArrowRight,
  CodeXml,
  Database,
  FolderPlus,
  Globe2,
  Layers3,
  Megaphone,
  Play,
  SquareUser,
  UsersRound,
} from "lucide-react";
import { call, useRead, type CommandArgs } from "./api";
import { languages, Locale, useText, type Language } from "./i18n";
import { Alert, Brand } from "./ui";
import { Desk } from "./Desk";
import { PreferencesProvider } from "./Preferences";
type Seats = Record<string, string>;
const templates = [
  ["demo", "Open demo", "Try a sample task with the offline simulator.", Play],
  ["blank", "Blank", "Start with just an owner.", FolderPlus],
  ["solo", "Solo founder", "Eight roles and daily schedules.", Layers3],
  [
    "existing",
    "Existing team",
    "Six people and a marketing assistant.",
    UsersRound,
  ],
  ["software", "Software team", "Product and engineering.", CodeXml],
  ["marketing", "Marketing team", "Plan research and content.", Megaphone],
  ["personal", "Personal office", "Organize individual work.", SquareUser],
] as const;
function Setup({
  open,
  cancel,
  spaces,
}: {
  open: (id: string) => void;
  cancel?: () => void;
  spaces: string[];
}) {
  const t = useText();
  const [template, pick] = useState("demo");
  const [overrides, assign] = useState<Seats>({});
  const [definition, edit] = useState("");
  const [name, setName] = useState("");
  const [busy, wait] = useState(false);
  const [error, setError] = useState<unknown>();
  const client = useQueryClient();
  const [preview, show] = useState<React.ReactElement>();
  const importing = !!definition.trim();
  const slug = name || (importing ? "imported" : template);
  async function inspect() {
    wait(true);
    setError(undefined);
    try {
      const [{ ImportReview }, value] = await Promise.all([
        import("./ImportReview"),
        call("", "template-preview", { template: "personal", definition }),
      ]);
      show(<ImportReview value={value} />);
    } catch (e) {
      setError(e);
    } finally {
      wait(false);
    }
  }
  async function create() {
    if (busy || (importing && !preview)) return;
    wait(true);
    setError(undefined);
    const args: CommandArgs<"init"> = definition.trim()
      ? { template: "personal", definition }
      : { template, seed: template === "demo" ? "true" : "false" };
    if (!definition.trim() && Object.keys(overrides).length)
      args.seats = JSON.stringify(overrides);
    try {
      await call(slug, "init", args);
      client.setQueryData<string[]>(["", "workspaces", {}], (latest) =>
        Array.from(new Set([...(latest ?? spaces), slug])),
      );
      open(slug);
    } catch (e) {
      setError(e);
    } finally {
      wait(false);
    }
  }
  return (
    <div className="setup">
      <header>
        <Brand />
        <span className="local">
          <Database />
          {t("Local only")}
        </span>
      </header>
      <main>
        <h1>{t("Choose a starting point")}</h1>
        <p>
          <span>{t(description)}</span>{" "}
          <span>
            {t("Everything stays on this device. Schedules start disabled.")}
          </span>
        </p>
        <div className="templates">
          {templates.map(([id, title, body, Icon]) => (
            <button
              key={id}
              onClick={() => {
                pick(id);
                assign({});
                edit("");
                setError(undefined);
                show(undefined);
              }}
              aria-pressed={template === id && !definition.trim()}
              disabled={busy}
            >
              <Icon />
              <strong>{t(title)}</strong>
              <span>{t(body)}</span>
            </button>
          ))}
        </div>
        {!definition.trim() && template !== "demo" && template !== "blank" && (
          <Seats {...{ template, overrides, assign }} />
        )}
        <details>
          <summary>{t("Import template")}</summary>
          <label>
            {t("JSON")}
            <textarea
              rows={4}
              value={definition}
              disabled={busy}
              onChange={(e) => {
                edit(e.target.value);
                show(undefined);
                setError(undefined);
              }}
            />
          </label>
        </details>
        {importing &&
          (preview ?? (
            <button
              type="button"
              disabled={busy}
              onClick={() => void inspect()}
            >
              {t("Review template")}
            </button>
          ))}
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void create();
          }}
        >
          <label>
            {t("Workspace ID")}
            <input
              aria-describedby="hint"
              maxLength={48}
              pattern="[a-z0-9\-]+"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder={importing ? "imported" : template}
            />
            <small id="hint">
              {t("Lowercase letters, digits and hyphens")}
            </small>
          </label>
          {cancel && (
            <button type="button" disabled={busy} onClick={cancel}>
              {t("Cancel")}
            </button>
          )}
          {spaces.includes(slug) ? (
            <button
              type="button"
              className="primary"
              onClick={() => open(slug)}
            >
              {t("Workspace")} · {slug} <ArrowRight />
            </button>
          ) : (
            <button
              className="primary"
              disabled={busy || (importing && !preview)}
            >
              {busy ? t("Loading…") : t("Create workspace")} <ArrowRight />
            </button>
          )}
        </form>
        <Alert error={error} />
      </main>
    </div>
  );
}
function Seats({
  template,
  overrides,
  assign,
}: {
  template: string;
  overrides: Seats;
  assign: (next: Seats) => void;
}) {
  const t = useText();
  const roles = useRead("", ["template-preview", { template }]);
  return (
    <section className="card seats">
      <h2>{t("Who holds each role?")}</h2>
      <p>{t("Changing a seat removes its preset schedules.")}</p>
      <Alert error={roles.error} />
      <div className="fields">
        {roles.data?.agents.map((a) => (
          <label key={a.id}>
            {t(a.role)}
            <select
              value={overrides[a.id] ?? a.kind}
              onChange={(e) => {
                const next = { ...overrides };
                if (e.target.value === a.kind) delete next[a.id];
                else next[a.id] = e.target.value;
                assign(next);
              }}
            >
              <option value="human">{t("human")}</option>
              <option value="agent">{t("Agent")}</option>
            </select>
          </label>
        ))}
      </div>
    </section>
  );
}
function Session({
  setLanguage,
  language,
}: {
  language: Language;
  setLanguage: (l: Language) => void;
}) {
  const spaces = useRead("", ["workspaces", {}], 5000);
  const t = useText();
  const picker = (
    <label className="locale">
      <Globe2 />
      <select
        aria-label={t("Language")}
        value={language}
        onChange={(e) => setLanguage(e.target.value as Language)}
      >
        {Object.entries(languages).map(([id, name]) => (
          <option key={id} value={id}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
  if (!spaces.data)
    return (
      <main>
        {!spaces.isPending && picker}
        <Alert error={spaces.error} />
        {spaces.isPending ? (
          t("Loading…")
        ) : (
          <button onClick={() => spaces.refetch()}>{t("Retry")}</button>
        )}
      </main>
    );
  return <WorkspaceSession spaces={spaces.data} picker={picker} />;
}

// Initialize the selection exactly once. A CLI-created workspace can sort
// ahead of the current one or arrive while an onboarding form is open.
function WorkspaceSession({
  spaces,
  picker,
}: {
  spaces: string[];
  picker: React.ReactNode;
}) {
  const [current, setCurrent] = useState(spaces[0]);
  const [creating, setCreating] = useState(!current);
  const workspace = creating ? undefined : current;
  function select(id: string) {
    if (id) setCurrent(id);
    setCreating(!id);
  }
  return workspace ? (
    <PreferencesProvider key={workspace}>
      <Desk
        key={workspace}
        workspace={workspace}
        spaces={spaces}
        select={select}
        picker={picker}
      />
    </PreferencesProvider>
  ) : (
    <>
      <PreferencesProvider>
        <div className="onboard">{picker}</div>
        <Setup
          spaces={spaces}
          open={select}
          cancel={
            spaces.length ? () => select(current || spaces[0]) : undefined
          }
        />
      </PreferencesProvider>
    </>
  );
}
export function App() {
  const [language, setLanguage] = useState<Language>(() => {
    const pref = localStorage.getItem("locale");
    return pref === "de" || pref === "vi" ? pref : "en";
  });
  useEffect(() => {
    document.documentElement.lang = language;
    localStorage.setItem("locale", language);
  }, [language]);
  return (
    <Locale.Provider value={language}>
      <Session language={language} setLanguage={setLanguage} />
    </Locale.Provider>
  );
}
