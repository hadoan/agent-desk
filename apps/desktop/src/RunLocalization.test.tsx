import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Editor } from "./Editor";
import { agentFixture, emptySnapshot, manualRun } from "./fixtures";
import { Locale } from "./i18n";
import { Appearance, DesktopAlerts, PreferencesProvider } from "./Preferences";
import type { Panel } from "./navigation";

vi.mock("./WindowsControls", () => ({ WindowsControls: () => null }));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  localStorage.clear();
});

describe.each([
  {
    lang: "de",
    activity: "Aktivität",
    waiting: "Warten auf Wiederholung",
    proposal: "Änderungen anfordern",
    attempt: "Versuch",
    runtime: "CLI-Demo",
    expired: "Zeitüberschreitung",
    failed: "Anbieterprozess beendet",
    decided: "Entscheidung gespeichert",
    search: "Arbeitsbereich durchsuchen · Strg K",
    alerts: "Desktop-Benachrichtigungen",
    body: "Neue Einträge im Posteingang.",
  },
  {
    lang: "vi",
    activity: "Hoạt động",
    waiting: "Chờ thử lại",
    proposal: "Yêu cầu sửa",
    attempt: "Lần thử",
    runtime: "Bản thử CLI",
    expired: "Đã hết thời gian chờ",
    failed: "Tiến trình nhà cung cấp đã thoát",
    decided: "Đã lưu quyết định",
    search: "Tìm trong không gian · Ctrl K",
    alerts: "Thông báo trên máy tính",
    body: "Bạn có mục mới trong hộp thư.",
  },
] as const)("run details in $lang", (labels) => {
  it("translates retries and the recorded attempt, preserving the original draft and decision identity", () => {
    const s = emptySnapshot(),
      save = vi.fn(async () => {}),
      open = vi.fn();
    const agent = agentFixture("Today");
    s.agents = [agent];
    const run = {
      ...manualRun(agent.id),
      status: "retry_wait",
      text: "timeout",
      task: "Agent",
      runtime: "demo-cli",
      fingerprint: "abc123",
    };
    s.runs = [run];
    s.attempts = [
      {
        run: run.id,
        number: 1,
        started: 1,
        ended: 4,
        outcome: "failed",
        runtime: "demo-cli / model-id",
        skill_digest: "rev",
        tokens: null,
        input_tokens: "18446744073709551615",
        output_tokens: 0,
        cost: null,
      },
    ];
    const view = (panel: Panel) => (
      <Locale.Provider value={labels.lang}>
        <Editor
          panel={panel}
          workspace="sample"
          s={s}
          save={save}
          open={open}
        />
      </Locale.Provider>
    );
    const mounted = render(view({ kind: "agent", record: agent }));
    fireEvent.click(
      screen.getByRole("button", {
        name: labels.activity + " · " + labels.waiting,
      }),
    );
    expect(open).toHaveBeenCalledWith({ kind: "run", record: run });
    mounted.rerender(view({ kind: "run", record: run }));
    const attempt = screen.getByText(
      (_, e) =>
        e?.tagName === "SMALL" &&
        !!e.textContent?.startsWith(labels.attempt + " #1"),
    );
    expect(attempt.textContent).toContain(labels.runtime);
    expect(attempt.textContent).toContain("18446744073709551615");
    expect(attempt.textContent).toContain(
      labels.lang === "de" ? "Ausgabetoken 0" : "Token đầu ra 0",
    );
    expect(screen.getByText(labels.expired)).toBeTruthy();
    expect(screen.getByText("timeout")).toBeTruthy();
    // The same word can be arbitrary user data in a successful draft.
    const draft = {
      ...run,
      status: "succeeded",
      decision: "pending",
      expires: 9999999999,
    };
    s.runs = [draft];
    mounted.rerender(view({ kind: "run", record: draft }));
    expect(screen.queryByText(labels.expired)).toBeNull();
    expect(screen.getByText("timeout", { selector: "pre" })).toBeTruthy();
    expect(screen.getByDisplayValue("timeout")).toBeTruthy();
    expect(screen.getByText("Agent · Today")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: labels.proposal }));
    expect(save).toHaveBeenCalledWith("decide", {
      id: run.id,
      fingerprint: run.fingerprint,
      decision: "changes",
    });
  });

  it("keeps diagnostic codes, event metadata and raw evidence intact", () => {
    const s = emptySnapshot();
    const run = manualRun("writer");
    s.runs = [run];
    s.transmissions[run.id] = {
      provider: "native-v1",
      model: "model",
      scheduled: false,
      at: 1,
      destination: "local",
      fingerprint: "abc123",
      outcome: "provider exited (dead)",
    };
    const view = (panel: Panel) => (
      <Locale.Provider value={labels.lang}>
        <Editor
          panel={panel}
          workspace="sample"
          s={s}
          save={vi.fn()}
          open={vi.fn()}
        />
      </Locale.Provider>
    );
    const mounted = render(view({ kind: "run", record: run }));
    expect(screen.getByText(labels.failed + " (dead)")).toBeTruthy();
    expect(screen.getByText(/"provider exited \(dead\)"/)).toBeTruthy();
    const event = {
      at: 1,
      id: "e-1",
      actor: "Review",
      action: "decide",
      version: "17",
    };
    mounted.rerender(view({ kind: "event", record: event }));
    expect(screen.getByText(labels.decided)).toBeTruthy();
    expect(screen.getByText("Review")).toBeTruthy();
    expect(screen.getByText("17")).toBeTruthy();
    expect(screen.getByText(/"action": "decide"/)).toBeTruthy();
  });

  it("localizes the search shortcut and opted-in alert without disclosing any task content", () => {
    const notify = vi.fn();
    vi.stubGlobal(
      "Notification",
      class {
        static permission = "granted";
        constructor(title: string, options: NotificationOptions) {
          notify(title, options);
        }
        close() {}
      },
    );
    const s = emptySnapshot();
    const view = () => (
      <Locale.Provider value={labels.lang}>
        <PreferencesProvider>
          <Appearance />
          <DesktopAlerts s={{ ...s }} />
        </PreferencesProvider>
      </Locale.Provider>
    );
    const mounted = render(view());
    expect(screen.getByText(labels.search)).toBeTruthy();
    fireEvent.click(screen.getByLabelText(labels.alerts));
    expect(notify).not.toHaveBeenCalled();
    s.runs = [
      {
        ...manualRun("sensitive"),
        status: "succeeded",
        decision: "pending",
        text: "private",
      },
    ];
    mounted.rerender(view());
    mounted.rerender(view());
    expect(notify).toHaveBeenCalledTimes(1);
    expect(notify).toHaveBeenCalledWith("Agent Desk", {
      body: labels.body,
      tag: "agentdesk-inbox",
      silent: true,
    });
  });
});
