import { useContext, useState } from "react";
import { Keyboard, Power } from "lucide-react";
import { Locale, useText } from "./i18n";
import { call, problem, type Command } from "./api";

import type { Responses } from "./generated";
import { useWarning } from "./ui";
type Settings = Responses["desktop-settings"];
const shortcuts = ["off", "Ctrl+Shift+F9", "Ctrl+Shift+F10", "Ctrl+Shift+F11"];
const strings: Record<string, [string, string]> = {
  "Windows controls": ["Windows-Einstellungen", "Điều khiển Windows"],
  "Show Agent Desk from any app": [
    "Agent Desk aus jeder Anwendung einblenden",
    "Hiện Agent Desk từ ứng dụng khác",
  ],
  "Global shortcut": [
    "Systemweite Tastenkombination",
    "Phím tắt toàn hệ thống",
  ],
  Off: ["Aus", "Tắt"],
  "Show the window only. No run starts.": [
    "Zeigt nur das Fenster an. Startet keinen Lauf.",
    "Chỉ hiện cửa sổ. Không bắt đầu lượt chạy.",
  ],
  "Shortcut already in use": [
    "Tastenkombination bereits belegt",
    "Phím tắt đã được sử dụng",
  ],
  "The saved shortcut is unavailable. Try another combination or retry.": [
    "Die gespeicherte Tastenkombination ist nicht verfügbar. Andere Kombination wählen oder erneut versuchen.",
    "Phím tắt đã lưu không khả dụng. Chọn tổ hợp khác hoặc thử lại.",
  ],
  "Windows settings unavailable": [
    "Windows-Einstellungen nicht verfügbar",
    "Tùy chọn Windows không khả dụng",
  ],
  "Open at Windows sign-in": [
    "Bei Windows-Anmeldung öffnen",
    "Mở khi đăng nhập Windows",
  ],
  "Registered for this Windows user": [
    "Für diesen Windows-Benutzer registriert",
    "Đã đăng ký cho người dùng Windows này",
  ],
  "Confirm in Windows. Startup opens the app and runs any enabled schedules. Windows can delay or block startup.":
    [
      "In Windows bestätigen. Beim Start öffnet sich die App und aktive Zeitpläne werden ausgeführt. Windows kann den Start verzögern oder blockieren.",
      "Xác nhận trong Windows. Ứng dụng và lịch đã bật sẽ hoạt động khi khởi chạy. Windows có thể trì hoãn hoặc chặn khởi chạy.",
    ],
  "Startup entry belongs to another installation": [
    "Autostart-Eintrag gehört zu einer anderen Installation",
    "Mục khởi chạy thuộc bản cài đặt khác",
  ],
  "Startup requires a release build, the standard data folder and access to Windows settings.":
    [
      "Für Autostart sind eine Release-Version, der Standarddatenordner und Zugriff auf die Windows-Einstellungen erforderlich.",
      "Khởi chạy tự động cần bản phát hành, thư mục dữ liệu mặc định và quyền truy cập cài đặt Windows.",
    ],
  "Remove startup registration": ["Autostart deaktivieren", "Tắt tự khởi chạy"],
  "Register startup": ["Autostart aktivieren", "Đăng ký tự khởi chạy"],
  "Nothing changed": ["Keine Änderung", "Không có thay đổi"],
};

export function WindowsControls() {
  const language = useContext(Locale);
  const original = useText();
  const t = (key: string) =>
    language === "en"
      ? key
      : (strings[key]?.[language === "de" ? 0 : 1] ?? original(key));
  const [settings, set] = useState<Settings>();
  const [key, select] = useState("off");
  const [message, notify] = useState("");
  const [error, fail, reference] = useWarning();
  const [busy, wait] = useState(false);
  async function request(
    ...command: Extract<
      Command,
      ["desktop-settings" | "desktop-shortcut" | "desktop-startup", unknown]
    >
  ) {
    if (busy) return;
    wait(true);
    fail("");
    notify("");
    try {
      const updated = await call("", ...command);
      if (!updated || !shortcuts.includes(updated.shortcut)) throw new Error();
      set(updated);
      select(updated.shortcut);
      if (command[0] !== "desktop-settings")
        notify(updated.cancelled ? "Nothing changed" : "Saved");
    } catch (e) {
      const text = problem(e);
      fail(
        Object.hasOwn(strings, text) ? text : "Windows settings unavailable",
        e,
      );
    } finally {
      wait(false);
    }
  }
  const registered = settings?.startup === "registered";
  const retry =
    !!settings &&
    !settings.active &&
    key !== "off" &&
    settings.shortcut === key;
  return (
    <details
      onToggle={(e) => {
        if (e.currentTarget.open) void request("desktop-settings", {});
      }}
    >
      <summary>{t("Windows controls")}</summary>
      <fieldset disabled={busy} aria-busy={busy}>
        {settings && (
          <>
            <div className="block">
              <strong>
                <Keyboard /> {t("Show Agent Desk from any app")}
              </strong>
              <small>{t("Show the window only. No run starts.")}</small>
              {!settings.shortcutAvailable ? (
                <p>{t("Windows settings unavailable")}</p>
              ) : (
                <>
                  <p>
                    {t("Global shortcut")} ·{" "}
                    {settings.active ? settings.shortcut : t("Off")}
                  </p>
                  {!settings.active && settings.shortcut !== "off" && (
                    <p className="warn">
                      {t(
                        "The saved shortcut is unavailable. Try another combination or retry.",
                      )}
                    </p>
                  )}
                  <div className="actions">
                    <select
                      aria-label={t("Global shortcut")}
                      value={key}
                      onChange={(e) => {
                        select(e.target.value);
                        fail("");
                        notify("");
                      }}
                    >
                      {shortcuts.map((x) => (
                        <option key={x} value={x}>
                          {x === "off" ? t("Off") : x}
                        </option>
                      ))}
                    </select>
                    <button
                      disabled={!retry && settings.shortcut === key}
                      onClick={() => request("desktop-shortcut", { key })}
                    >
                      {t(retry ? "Retry" : "Save")}
                    </button>
                  </div>
                </>
              )}
            </div>
            <div className="block">
              <strong>
                <Power /> {t("Open at Windows sign-in")}
              </strong>
              {settings.startup === "conflict" ? (
                <p className="warn">
                  {t("Startup entry belongs to another installation")}
                </p>
              ) : settings.startup === "unavailable" ? (
                <p>
                  {t(
                    "Startup requires a release build, the standard data folder and access to Windows settings.",
                  )}
                </p>
              ) : (
                <>
                  <p>
                    {t(registered ? "Registered for this Windows user" : "Off")}
                  </p>
                  <small>
                    {t(
                      "Confirm in Windows. Startup opens the app and runs any enabled schedules. Windows can delay or block startup.",
                    )}
                  </small>
                  <div className="actions">
                    <button
                      onClick={() =>
                        request("desktop-startup", {
                          enabled: String(!registered),
                          language,
                        })
                      }
                    >
                      {t(
                        registered
                          ? "Remove startup registration"
                          : "Register startup",
                      )}
                    </button>
                  </div>
                </>
              )}
            </div>
          </>
        )}
        {busy && <p role="status">{t("Loading…")}</p>}
        {message && <p role="status">{t(message)}</p>}
        {error && (
          <p role="alert">
            {t(error)}
            {reference}
          </p>
        )}
        {error && !settings && (
          <button onClick={() => request("desktop-settings", {})}>
            {t("Retry")}
          </button>
        )}
      </fieldset>
    </details>
  );
}
