import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useText } from "./i18n";
import type { Snapshot } from "./api";
import { Card } from "./ui";
import { WindowsControls } from "./WindowsControls";

const modes = ["Light", "Dark", "System", "High contrast"];
const sizes = ["100", "125", "150", "175", "200"];
function preference(name: string, choices: string[]) {
  const saved = localStorage.getItem(name);
  return saved && choices.includes(saved) ? saved : choices[0];
}

function usePreferences() {
  const [theme, setTheme] = useState(() => preference("theme", modes));
  const [size, setSize] = useState(() => preference("size", sizes));
  const [alerts, setAlerts] = useState<"off" | "on" | "unavailable">("off");
  useEffect(() => {
    const media = window.matchMedia?.("(prefers-color-scheme: dark)");
    const apply = () => {
      document.documentElement.dataset.theme =
        theme === "System" ? (media?.matches ? "Dark" : "Light") : theme;
    };
    apply();
    media?.addEventListener("change", apply);
    localStorage.setItem("theme", theme);
    return () => media?.removeEventListener("change", apply);
  }, [theme]);
  useEffect(() => {
    document.documentElement.dataset.size = size;
    localStorage.setItem("size", size);
  }, [size]);
  return { theme, setTheme, size, setSize, alerts, setAlerts };
}

const Preferences = createContext<ReturnType<typeof usePreferences> | null>(
  null,
);
export function PreferencesProvider({ children }: { children: ReactNode }) {
  return (
    <Preferences.Provider value={usePreferences()}>
      {children}
    </Preferences.Provider>
  );
}

export function Appearance() {
  const t = useText();
  const { size, theme, alerts, setAlerts, setTheme, setSize } =
    useContext(Preferences)!;
  const [asking, wait] = useState(false);
  async function toggle() {
    if (alerts === "on") {
      setAlerts("off");
      return;
    }
    wait(true);
    try {
      const permission =
        Notification.permission === "default"
          ? await Notification.requestPermission()
          : Notification.permission;
      setAlerts(permission === "granted" ? "on" : "unavailable");
    } catch {
      setAlerts("unavailable");
    } finally {
      wait(false);
    }
  }
  return (
    <Card title="Preferences">
      <div className="fields">
        <label>
          {t("Theme")}
          <select value={theme} onChange={(e) => setTheme(e.target.value)}>
            {modes.map((m) => (
              <option key={m} value={m}>
                {t(m)}
              </option>
            ))}
          </select>
        </label>
        <label>
          {t("Text size")}
          <select value={size} onChange={(e) => setSize(e.target.value)}>
            {sizes.map((n) => (
              <option key={n} value={n}>
                {n}%
              </option>
            ))}
          </select>
        </label>
      </div>
      <label className="check">
        <input
          type="checkbox"
          checked={alerts === "on"}
          disabled={asking || typeof Notification === "undefined"}
          onChange={toggle}
        />
        {t("Desktop notifications")}
      </label>
      <small>
        {t(
          "Until you switch workspaces or quit. Alerts never include workspace names or content.",
        )}
      </small>
      {(alerts === "unavailable" || typeof Notification === "undefined") && (
        <p role="status">
          {t("Desktop alerts unavailable. Check your inbox for updates.")}
        </p>
      )}
      <WindowsControls />
      <details>
        <summary>{t("Keyboard shortcuts")}</summary>
        <p>{t("Search workspace")} · {t("Ctrl K")}</p>
        <p>{t("Today")} · Alt 1</p>
        <p>{t("Work")} · Alt 2</p>
        <p>{t("Inbox")} · Alt 3</p>
        <p>{t("Close")} · Esc</p>
      </details>
    </Card>
  );
}

export function useDesktopAlerts() {
  const { alerts } = useContext(Preferences)!;
  return alerts === "on";
}

// Keep notification keys in memory and discard the entire baseline at a workspace change.
export function DesktopAlerts({ s }: { s: Snapshot }) {
  const t = useText();
  const { alerts, setAlerts } = useContext(Preferences)!;
  const previous = useRef<Set<string> | null>(null);
  const visible = useRef<Notification | null>(null);
  useEffect(
    () => () => {
      visible.current?.close();
      visible.current = null;
    },
    [alerts],
  );
  useEffect(() => {
    // The ordinary dashboard can remain visible during opt-in. Wait for the
    // complete ID list before establishing a notification baseline.
    if (alerts !== "on" || (s.window && !s.window.unread_ids)) {
      previous.current = null;
      return;
    }
    const messages =
      s.window?.unread_ids ?? s.messages.filter((m) => !m.ack).map((m) => m.id);
    const keys = [
      ...messages.map((id) => "message/" + id),
      ...s.runs
        .filter((r) => r.decision === "pending" || r.status === "manual")
        .map((r) => "run/" + r.id + "/" + r.fingerprint),
      ...s.board.posts
        .filter((p) => p.status === "pending")
        .map((p) => "post/" + p.fingerprint),
      ...s.board.flows
        .filter((f) => f.status === "active")
        .flatMap((f) =>
          f.steps
            .filter((x) => x.gate && x.status === "ready")
            .map((x) => "gate/" + f.id + "/" + x.id),
        ),
    ];
    const changed =
      previous.current && keys.some((k) => !previous.current?.has(k));
    previous.current = new Set(keys);
    if (!changed) return;
    try {
      if (Notification.permission !== "granted") {
        setAlerts("unavailable");
        return;
      }
      visible.current?.close();
      visible.current = new Notification("Agent Desk", {
        body: t("Your inbox needs attention."),
        tag: "agentdesk-inbox",
        silent: true,
      });
      visible.current.onerror = () => setAlerts("unavailable");
    } catch {
      setAlerts("unavailable");
    }
  }, [s, alerts, t, setAlerts]);
  return null;
}
