import { useEffect, useRef, useState, type FormEvent } from "react";
import { call, useRead } from "./api";
import type {
  BrowserBoard,
  BrowserFrameView,
  BrowserProfileView,
} from "./generated";
import { Alert, Badge, Card } from "./ui";
import { useStamp, useText } from "./i18n";
import "./Browser.css";

type Ask = { text: string; run: () => Promise<unknown> };
const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
function fields(form: HTMLFormElement) {
  const found: Record<string, string> = {};
  for (const [key, value] of new FormData(form))
    if (typeof value === "string" && value.trim()) found[key] = value.trim();
  return found;
}

/** Live pixels in, human input out. Nothing here is kept in state or logged. */
function Viewport({
  workspace,
  profile,
}: {
  workspace: string;
  profile: BrowserProfileView;
}) {
  const t = useText();
  const [frame, setFrame] = useState<BrowserFrameView>();
  const control = useRef({ owner: "", generation: 0 });
  const queue = useRef<object[]>([]);
  const sending = useRef(false);
  const moved = useRef(0);
  control.current = {
    owner: profile.live.owner,
    generation: profile.live.generation,
  };
  const id = profile.id;
  useEffect(() => {
    let active = true;
    let after = 0;
    void (async () => {
      while (active) {
        try {
          const next = await call(workspace, "browser-frame", {
            profile: id,
            after: String(after),
          });
          if (!active) return;
          if (next.data) {
            after = next.sequence;
            setFrame(next);
          } else await wait(next.open ? 120 : 1000);
        } catch {
          await wait(1000);
        }
      }
    })();
    return () => {
      active = false;
      queue.current = [];
    };
  }, [workspace, id]);
  const human = profile.live.owner === "human";
  async function pump() {
    if (sending.current) return;
    sending.current = true;
    while (queue.current.length) {
      const events = queue.current.splice(0, 32);
      try {
        await call(workspace, "browser-input", {
          profile: id,
          generation: String(control.current.generation),
          events: JSON.stringify(events),
        });
      } catch {
        // Control changed or the tab closed. Queued input is discarded.
        queue.current = [];
      }
    }
    sending.current = false;
  }
  function send(event: object) {
    if (control.current.owner !== "human") return;
    queue.current.push(event);
    void pump();
  }
  function point(e: {
    clientX: number;
    clientY: number;
    currentTarget: Element;
  }) {
    const box = e.currentTarget.getBoundingClientRect();
    return {
      x: Math.min(1, Math.max(0, (e.clientX - box.left) / (box.width || 1))),
      y: Math.min(1, Math.max(0, (e.clientY - box.top) / (box.height || 1))),
    };
  }
  const keys = (down: boolean) => (e: React.KeyboardEvent) => {
    if (!human) return;
    const command = e.ctrlKey || e.metaKey;
    if (command && e.key.toLowerCase() === "v") return;
    if (e.key === "Tab" && !down) return;
    e.preventDefault();
    send({
      t: "k",
      d: down,
      key: e.key,
      code: e.code,
      text:
        e.key.length === 1 && !command ? e.key : e.key === "Enter" ? "\r" : "",
      m:
        (e.altKey ? 1 : 0) |
        (e.ctrlKey ? 2 : 0) |
        (e.metaKey ? 4 : 0) |
        (e.shiftKey ? 8 : 0),
    });
  };
  return (
    <div
      className="browser-viewport"
      data-owner={profile.live.owner}
      tabIndex={human ? 0 : -1}
      role="application"
      aria-label={t("Browser viewport")}
      onKeyDown={keys(true)}
      onKeyUp={keys(false)}
      onPaste={(e) => {
        e.preventDefault();
        const text = e.clipboardData.getData("text");
        if (text) send({ t: "t", text });
      }}
      onMouseDown={(e) => {
        e.currentTarget.focus();
        send({ t: "p", k: "d", ...point(e) });
      }}
      onMouseUp={(e) => send({ t: "p", k: "u", ...point(e) })}
      onMouseMove={(e) => {
        const now = Date.now();
        if (now - moved.current < 60) return;
        moved.current = now;
        send({ t: "p", k: "m", ...point(e) });
      }}
      onWheel={(e) => send({ t: "w", ...point(e), dx: e.deltaX, dy: e.deltaY })}
      onContextMenu={(e) => e.preventDefault()}
    >
      {frame?.data ? (
        <img
          alt=""
          draggable={false}
          src={"data:image/jpeg;base64," + frame.data}
          width={frame.width}
          height={frame.height}
        />
      ) : (
        <p role="status">{t("Waiting for the page…")}</p>
      )}
    </div>
  );
}

function Access({
  workspace,
  profile,
  board,
  act,
}: {
  workspace: string;
  profile: BrowserProfileView;
  board: BrowserBoard;
  act: (run: () => Promise<unknown>) => Promise<void>;
}) {
  const t = useText();
  const goals = useRead(workspace, ["objectives", {}]);
  const grants = board.grants.filter(
    (g) => g.active && g.recipe.includes('"profile":"' + profile.id + '"'),
  );
  function grant(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = fields(e.currentTarget);
    if (!f.agent || !f.objective) return;
    void act(() =>
      call(workspace, "browser-grant", {
        id: "browser-" + crypto.randomUUID().slice(0, 8),
        profile: profile.id,
        agent: f.agent,
        objective: f.objective,
        scope: f.scope === "interact" ? "interact" : "read",
        confirm: "browser",
        uses: "20",
        minutes: "60",
      }),
    );
  }
  return (
    <Card title="Agent access">
      {grants.length === 0 && (
        <p>{t("No agent has access to this profile.")}</p>
      )}
      <ul className="browser-grants">
        {grants.map((g) => (
          <li key={g.id}>
            <strong>{g.agent}</strong> · {g.objective} ·{" "}
            <Badge>{g.capability}</Badge> · {g.remaining} {t("steps left")}
          </li>
        ))}
      </ul>
      <form className="browser-grant" onSubmit={grant}>
        <label>
          {t("Agent ID")}
          <input name="agent" required maxLength={48} />
        </label>
        <label>
          {t("Objective")}
          <select name="objective" required defaultValue="">
            <option value="" disabled>
              {t("Choose an objective")}
            </option>
            {goals.data?.objectives.map((g) => (
              <option key={g.id} value={g.id}>
                {g.title}
              </option>
            ))}
          </select>
        </label>
        <label>
          {t("Scope")}
          <select name="scope" defaultValue="read">
            <option value="read">{t("Read pages")}</option>
            <option value="interact">
              {t("Read, click and fill non-sensitive fields")}
            </option>
          </select>
        </label>
        <button type="submit">{t("Authorize for 60 minutes")}</button>
      </form>
      <small>
        {t(
          "Agents can browse public HTTPS sites using this profile’s sessions. Profile changes end access. Authorize one-time writes in the CLI.",
        )}
      </small>
    </Card>
  );
}

export function Browser({ workspace }: { workspace: string }) {
  const t = useText();
  const stamp = useStamp();
  const board = useRead(workspace, ["browser-profiles", {}], 2000);
  const [chosen, choose] = useState("");
  const [ask, setAsk] = useState<Ask>();
  const [error, setError] = useState<unknown>();
  const [busy, setBusy] = useState(false);
  const profiles = board.data?.profiles ?? [];
  const listed = profiles.find((p) => p.id === chosen) ?? profiles[0];
  const status = useRead(
    workspace,
    ["browser-status", { profile: listed?.id ?? "" }],
    listed?.live.open ? 2000 : false,
  );
  if (board.isPending) return <p role="status">{t("Loading…")}</p>;
  if (board.error) return <Alert error={board.error} />;
  const engine = board.data.engine;
  if (!listed)
    return (
      <Card title="Browser">
        <p>
          {t(
            "No browser profile yet. Add one under Settings, Browser profiles.",
          )}
        </p>
      </Card>
    );
  const profile =
    listed.live.open && status.data?.id === listed.id ? status.data : listed;
  const live = profile.live;
  async function act(run: () => Promise<unknown>) {
    setBusy(true);
    setError(undefined);
    setAsk(undefined);
    try {
      await run();
    } catch (failure) {
      setError(failure);
    }
    setBusy(false);
    await Promise.all([board.refetch(), status.refetch()]);
  }
  const id = profile.id;
  const control = (to: string, confirm?: string) => () =>
    call(workspace, "browser-control", {
      profile: id,
      to,
      ...(confirm ? { confirm } : {}),
    });
  const handOver = (to: string): Ask => ({
    text:
      t("The agent will act in this tab as") +
      " " +
      profile.account +
      " · " +
      t("Public HTTPS browsing across sites"),
    run: control(to, "agent"),
  });
  const owner =
    live.owner === "human"
      ? "You have control"
      : live.owner === "agent"
        ? "The agent has control"
        : live.owner === "paused"
          ? "Paused. Nobody has control"
          : "Closed";
  return (
    <div className="browser-page">
      <header className="browser-bar">
        <label>
          {t("Profile")}
          <select value={id} onChange={(e) => choose(e.target.value)}>
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        <span className="browser-origin" title={live.url}>
          {live.origin || profile.origins[0]}
        </span>
        <strong className="browser-owner">{t(owner)}</strong>
        <span>
          {live.verified
            ? t("Verified account") + " · " + live.account
            : t("Account not verified")}
        </span>
        <span>{t(live.open ? "Connected" : "Not running")}</span>
      </header>
      {!engine.available && (
        <p role="alert">
          {t(
            "The embedded browser engine is not installed or not pinned. Set it up under Settings, Browser profiles. Handoffs keep working.",
          )}
        </p>
      )}
      {live.private && (
        <p className="browser-private" role="status">
          {t(
            "Human-only mode. Agents cannot see or act in this tab, and nothing you type is recorded.",
          )}
        </p>
      )}
      {live.attention && <p role="alert">{t(live.attention)}</p>}
      {Boolean(error) && <Alert error={error} />}
      <div className="browser-actions">
        {!live.open && (
          <button
            disabled={busy || !engine.available}
            onClick={() =>
              void act(() => call(workspace, "browser-open", { profile: id }))
            }
          >
            {t("Open")}
          </button>
        )}
        {live.open && live.owner === "human" && (
          <>
            <button
              disabled={busy}
              onClick={() =>
                void act(() =>
                  call(workspace, "browser-navigate", {
                    profile: id,
                    url: profile.start,
                  }),
                )
              }
            >
              {t("Sign in")}
            </button>
            <button
              disabled={busy}
              onClick={() =>
                void act(() =>
                  call(workspace, "browser-verify", { profile: id }),
                )
              }
            >
              {t("I have finished signing in")}
            </button>
            <button
              disabled={busy || !live.verified}
              onClick={() => setAsk(handOver("agent"))}
            >
              {t("Give control to agent")}
            </button>
          </>
        )}
        {live.owner === "agent" && (
          <button disabled={busy} onClick={() => void act(control("pause"))}>
            {t("Pause")}
          </button>
        )}
        {(live.owner === "agent" || live.owner === "paused") && (
          <button disabled={busy} onClick={() => void act(control("human"))}>
            {t("Take over")}
          </button>
        )}
        {live.owner === "paused" && (
          <button disabled={busy} onClick={() => setAsk(handOver("resume"))}>
            {t("Resume")}
          </button>
        )}
        {live.open && (
          <button
            disabled={busy}
            onClick={() =>
              void act(() => call(workspace, "browser-stop", { profile: id }))
            }
          >
            {t("Stop")}
          </button>
        )}
        <button
          disabled={busy}
          onClick={() =>
            void act(() => call(workspace, "browser-revoke", { profile: id }))
          }
        >
          {t("Revoke access")}
        </button>
        <button
          disabled={busy}
          onClick={() =>
            setAsk({
              text: t(
                "Delete the local session data of this profile? Agent access is revoked. This does not sign you out on the website and cannot be undone.",
              ),
              run: () =>
                call(workspace, "browser-clear", { profile: id, confirm: id }),
            })
          }
        >
          {t("Clear local session")}
        </button>
      </div>
      {ask && (
        <div
          className="browser-confirm"
          role="alertdialog"
          aria-label={ask.text}
        >
          <p>{ask.text}</p>
          <button disabled={busy} onClick={() => void act(ask.run)}>
            {t("Confirm")}
          </button>
          <button onClick={() => setAsk(undefined)}>{t("Cancel")}</button>
        </div>
      )}
      {live.open && (
        <Viewport key={id} workspace={workspace} profile={profile} />
      )}
      <div className="columns">
        <Card title="Activity">
          {live.activity.length === 0 && <p>{t("No results")}</p>}
          <ol className="browser-activity">
            {[...live.activity].reverse().map((event, index) => (
              <li key={index}>
                <time>{stamp(event.at)}</time> {t(event.text)}
              </li>
            ))}
          </ol>
          {profile.verified_at && (
            <small>
              {t("Last verified")} · {stamp(profile.verified_at)}
            </small>
          )}
        </Card>
        <Access
          workspace={workspace}
          profile={profile}
          board={board.data}
          act={act}
        />
      </div>
    </div>
  );
}

/** Settings section: the pinned engine and the reviewed profiles. */
export function BrowserProfiles({ workspace }: { workspace: string }) {
  const t = useText();
  const board = useRead(workspace, ["browser-profiles", {}]);
  const [error, setError] = useState<unknown>();
  const [found, setFound] = useState<{ path: string; sha256: string }>();
  const [editing, edit] = useState<BrowserProfileView | "new">();
  const [removing, remove] = useState("");
  async function act(run: () => Promise<unknown>) {
    setError(undefined);
    try {
      await run();
      edit(undefined);
      remove("");
    } catch (failure) {
      setError(failure);
    }
    await board.refetch();
  }
  if (board.isPending) return <p role="status">{t("Loading…")}</p>;
  if (board.error) return <Alert error={board.error} />;
  const { engine, profiles } = board.data;
  const current = editing === "new" ? undefined : editing;
  function check(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const path = fields(e.currentTarget).path;
    if (!path) return;
    void act(async () => {
      const seen = await call(workspace, "browser-engine", { path });
      setFound({ path, sha256: seen.sha256 });
    });
  }
  function saveProfile(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = fields(e.currentTarget);
    if (!f.name || !f.origins) return;
    const optional = Object.fromEntries(
      ["account", "check_url", "check_pointer", "check_selector", "start"]
        .filter((key) => f[key])
        .map((key) => [key, f[key]]),
    );
    void act(() =>
      call(workspace, "browser-profile", {
        name: f.name,
        origins: f.origins,
        ...optional,
        ...(current
          ? { id: current.id, revision: String(current.revision) }
          : {}),
      }),
    );
  }
  return (
    <Card title="Browser profiles">
      <p>
        {t(
          "A profile keeps one signed-in browser session for this workspace. Agents never receive passwords, cookies or raw browser control.",
        )}
      </p>
      {Boolean(error) && <Alert error={error} />}
      <h3>{t("Browser engine")}</h3>
      {engine.pinned ? (
        <p>
          {t(engine.available ? "Pinned" : "Pinned file is missing")} ·{" "}
          <code>{engine.sha256.slice(0, 16)}</code>
        </p>
      ) : (
        <p>{t("No engine is pinned. See docs/browser.md for build steps.")}</p>
      )}
      <form className="browser-engine" onSubmit={check}>
        <label>
          {t("Path to obscura.exe")}
          <input name="path" required />
        </label>
        <button type="submit">{t("Compute SHA-256")}</button>
      </form>
      {found && (
        <p>
          <code>{found.sha256}</code>{" "}
          <button
            onClick={() =>
              void act(async () => {
                await call(workspace, "browser-engine", {
                  path: found.path,
                  confirm: found.sha256,
                });
                setFound(undefined);
              })
            }
          >
            {t("Pin this engine after comparing the digest")}
          </button>
        </p>
      )}
      <h3>{t("Profiles")}</h3>
      {profiles.length === 0 && <p>{t("No results")}</p>}
      <ul className="browser-profiles">
        {profiles.map((p) => (
          <li key={p.id}>
            <strong>{p.name}</strong> · {p.origins.join(" ")} ·{" "}
            {p.account || t("No expected account")} · v{p.revision}
            <button onClick={() => edit(p)}>{t("Edit")}</button>
            <button onClick={() => remove(p.id)}>{t("Delete")}</button>
            {removing === p.id && (
              <span role="alertdialog" aria-label={t("Delete")}>
                {t(
                  "Delete this profile and its local session data? This does not sign you out on the website and cannot be undone.",
                )}{" "}
                <button
                  onClick={() =>
                    void act(() =>
                      call(workspace, "browser-profile-remove", {
                        id: p.id,
                        revision: String(p.revision),
                        confirm: p.id,
                      }),
                    )
                  }
                >
                  {t("Confirm")}
                </button>
                <button onClick={() => remove("")}>{t("Cancel")}</button>
              </span>
            )}
          </li>
        ))}
      </ul>
      {editing ? (
        <form
          className="browser-profile-form"
          key={current?.id ?? "new"}
          onSubmit={saveProfile}
        >
          <label>
            {t("Name")}
            <input
              name="name"
              required
              maxLength={80}
              defaultValue={current?.name}
            />
          </label>
          <label>
            {t(
              "Start, account check and write sites (HTTPS origins, separated by spaces)",
            )}
            <input
              name="origins"
              required
              placeholder="https://app.example.com"
              defaultValue={current?.origins.join(" ")}
            />
          </label>
          <label>
            {t("Expected account")}
            <input
              name="account"
              maxLength={160}
              defaultValue={current?.account}
            />
          </label>
          <label>
            {t("Account check page")}
            <input name="check_url" defaultValue={current?.check_url} />
          </label>
          <label>
            {t("JSON pointer to the account on that page")}
            <input
              name="check_pointer"
              placeholder="/account"
              defaultValue={current?.check_pointer}
            />
          </label>
          <label>
            {t("Or a CSS selector that shows the account")}
            <input
              name="check_selector"
              defaultValue={current?.check_selector}
            />
          </label>
          <label>
            {t("Start page")}
            <input name="start" defaultValue={current?.start} />
          </label>
          <small>
            {t(
              "Saving changes ends existing agent access to this profile. Stop the browser before editing.",
            )}
          </small>
          <button type="submit">{t("Save")}</button>
          <button type="button" onClick={() => edit(undefined)}>
            {t("Cancel")}
          </button>
        </form>
      ) : (
        <button onClick={() => edit("new")}>{t("New browser profile")}</button>
      )}
      <small>
        {t(
          "Session data stays on this computer in a private folder readable only by your Windows account. It is not encrypted and is never exported or backed up by Agent Desk.",
        )}
      </small>
    </Card>
  );
}
