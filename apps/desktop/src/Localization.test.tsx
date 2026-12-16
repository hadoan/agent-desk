import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import {
  cleanup,
  configure,
  render,
  screen,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { agentFixture, emptySnapshot, taskFixture } from "./fixtures";
import { faultMessages } from "./generated";
import { Locale, useText } from "./i18n";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
beforeAll(() => {
  configure({ asyncUtilTimeout: 8000 });
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
});
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  localStorage.clear();
  document.documentElement.lang = "en";
});

function firstRun() {
  const state = emptySnapshot();
  state.agents = [
    { ...agentFixture("dev-1"), role: "Developer 1", skill: "brief" },
  ];
  state.events = [
    { action: "release", actor: "owner", at: 1, id: "e1", version: "1" },
  ];
  vi.mocked(invoke).mockImplementation(async (_, payload) => {
    if (!payload || !("action" in payload)) throw Error("Missing action");
    switch (payload.action) {
      case "workspaces":
        return [];
      case "template-preview":
        return {
          agents: [{ ...state.agents[0], kind: "human", skill: "" }],
          skills: [],
          schedules: [],
        };
      case "init":
        return { ok: true };
      case "state":
        return structuredClone(state);
      case "task":
        state.tasks = [
          {
            ...taskFixture("T-1", "Today", ""),
            status: "open",
            priority: "high",
          },
        ];
        return { ok: true };
      case "claim":
        state.tasks[0].status = "claimed";
        state.tasks[0].owner = "dev-1";
        return { ok: true };
      default:
        throw Error("Unexpected desktop command");
    }
  });
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
  return userEvent.setup();
}

function FaultLabels() {
  const t = useText();
  return (
    <ul>
      {Object.entries(faultMessages).map(([code, text]) => (
        <li key={code}>{t(text)}</li>
      ))}
    </ul>
  );
}

describe.each([
  {
    language: "de",
    setup: "Vorlage wählen",
    existing: "Bestehendes Team",
    role: "Entwicklung 1",
    agent: "Agent",
    create: "Arbeitsbereich erstellen",
    today: "Heute",
    brief: "Tagesbericht",
    open: "Offene Aufgaben",
    review: "Prüfung nötig",
    next: "Nächste Starts",
    recent: "Letzte Änderungen",
    released: "Aufgabe freigegeben",
    add: "Neue Aufgabe",
    id: "Kennung",
    title: "Titel",
    priority: "Priorität",
    high: "Hoch",
    criteria: "Abnahmekriterien",
    save: "Speichern",
    claim: "Übernehmen",
    preview: "Vorschau · Manuell",
    complete: "Abschließen",
  },
  {
    language: "vi",
    setup: "Chọn mẫu bắt đầu",
    existing: "Nhóm hiện có",
    role: "Lập trình viên 1",
    agent: "Tác nhân",
    create: "Tạo không gian",
    today: "Hôm nay",
    brief: "Báo cáo ngày",
    open: "Nhiệm vụ mở",
    review: "Cần duyệt",
    next: "Lượt chạy kế tiếp",
    recent: "Thay đổi gần đây",
    released: "Đã trả lại nhiệm vụ",
    add: "Nhiệm vụ mới",
    id: "Mã định danh",
    title: "Tiêu đề",
    priority: "Ưu tiên",
    high: "Cao",
    criteria: "Điều kiện nghiệm thu",
    save: "Lưu",
    claim: "Nhận",
    preview: "Xem trước · Thủ công",
    complete: "Hoàn thành",
  },
] as const)("desktop locale $language", (labels) => {
  it("translates all reviewed fault messages", () => {
    render(
      <Locale.Provider value={labels.language}>
        <FaultLabels />
      </Locale.Provider>,
    );
    const rows = screen.getAllByRole("listitem");
    Object.values(faultMessages).forEach((source, index) => {
      expect(rows[index].textContent?.trim(), source).toBeTruthy();
      expect(rows[index].textContent, source).not.toBe(source);
    });
  });

  it("localizes setup, Today and the task editor while preserving IDs and user content", async () => {
    const user = firstRun();
    await user.selectOptions(
      await screen.findByLabelText("Language"),
      labels.language,
    );
    expect(document.documentElement.lang).toBe(labels.language);
    expect(localStorage.getItem("locale")).toBe(labels.language);
    expect(screen.getByRole("heading", { name: labels.setup })).toBeTruthy();
    await user.click(screen.getByText(labels.existing));
    const role = await screen.findByRole("combobox", { name: labels.role });
    await user.selectOptions(
      role,
      within(role).getByRole("option", { name: labels.agent }),
    );
    await user.click(screen.getByRole("button", { name: labels.create }));
    expect(invoke).toHaveBeenCalledWith("desk", {
      workspace: "existing",
      action: "init",
      args: {
        template: "existing",
        seed: "false",
        seats: JSON.stringify({ "dev-1": "agent" }),
      },
    });
    await screen.findByRole("heading", { name: labels.today });
    for (const name of [
      labels.brief,
      labels.open,
      labels.review,
      labels.next,
      labels.recent,
    ])
      expect(screen.getByRole("heading", { name })).toBeTruthy();
    expect(screen.getByText(labels.released)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: labels.add }));
    const editor = within(screen.getByRole("dialog"));
    await user.type(editor.getByLabelText(labels.id + " *"), "T-1");
    // A title that happens to be a UI dictionary key is still user content.
    await user.type(editor.getByLabelText(labels.title + " *"), "Today");
    await user.selectOptions(
      editor.getByRole("combobox", { name: labels.priority }),
      "high",
    );
    expect(editor.getByLabelText(labels.criteria)).toBeTruthy();
    await user.click(editor.getByRole("button", { name: labels.save }));
    expect(invoke).toHaveBeenCalledWith("desk", {
      workspace: "existing",
      action: "task",
      args: expect.objectContaining({
        id: "T-1",
        title: "Today",
        priority: "high",
      }),
    });
    await user.click(
      await screen.findByRole("button", {
        name: new RegExp("Today.*T-1.*" + labels.high),
      }),
    );
    await user.click(screen.getByRole("button", { name: labels.claim }));
    await user.click(
      await screen.findByRole("button", { name: /Today.*T-1.*dev-1/ }),
    );
    expect(screen.getByRole("button", { name: labels.complete })).toBeTruthy();
    expect(screen.getByRole("button", { name: labels.preview })).toBeTruthy();
  });
});
