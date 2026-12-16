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
import {
  agentFixture,
  emptySnapshot,
  manualRun,
  taskFixture,
} from "./fixtures";
import { Pages } from "./Pages";
import { faultMessages, type PermissionCapability } from "./generated";
import { Locale, useText } from "./i18n";
import { Engineering } from "./Engineering";
import { Pagination } from "./Pagination";
import { Permissions } from "./Permissions";
import { Spending } from "./Spending";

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
    review: "Prüfen · Gültig bis",
    submit: "Ergebnis einreichen",
    started: "Hintergrunddienst gestartet",
    stopped: "Hintergrunddienst gestoppt",
    handoff: "Übergabe gesendet",
    acknowledge: "Bestätigen",
    acknowledged: "Bestätigt",
  },
  {
    language: "vi",
    review: "Duyệt · Hết hạn lúc",
    submit: "Gửi kết quả",
    started: "Đã khởi động tiến trình nền",
    stopped: "Đã dừng tiến trình nền",
    handoff: "Đã gửi bàn giao",
    acknowledge: "Xác nhận",
    acknowledged: "Đã xác nhận",
  },
] as const)("review locale $language", (labels) => {
  it("switches deadlines and activity immediately while preserving handoff content and IDs", async () => {
    const user = userEvent.setup();
    const s = emptySnapshot();
    const expires = Date.UTC(2099, 6, 14, 11, 25) / 1000;
    const at = Date.UTC(2026, 1, 21, 17, 15) / 1000;
    s.runs = [
      {
        ...manualRun("writer"),
        id: "draft",
        task: "T-1",
        status: "succeeded",
        decision: "pending",
        expires,
      },
      { ...manualRun("writer"), id: "manual", task: "T-2" },
    ];
    s.messages = [
      {
        id: "m1",
        task: "T-2",
        agent: "worker",
        text: "Today",
        due: "",
        ack: false,
      },
      {
        id: "m2",
        task: "T-1",
        agent: "writer",
        text: "Review",
        due: "",
        ack: true,
      },
    ];
    s.events = ["worker-start", "handoff", "worker-stop"].map((action) => ({
      id: action,
      action,
      actor: "owner",
      version: "2",
      at,
    }));
    const client = new QueryClient();
    const save = vi.fn(async () => {});
    const view = (
      locale: "en" | typeof labels.language,
      page: "Today" | "Inbox",
    ) => (
      <QueryClientProvider client={client}>
        <Locale.Provider value={locale}>
          <Pages
            workspace="sample"
            page={page}
            s={s}
            query=""
            open={vi.fn()}
            save={save}
            go={vi.fn()}
          />
        </Locale.Provider>
      </QueryClientProvider>
    );
    document.documentElement.lang = "en";
    const mounted = render(view("en", "Today"));
    // The effect that sets document.lang runs after React renders the new locale.
    mounted.rerender(view(labels.language, "Today"));
    const local = (seconds: number) =>
      new Date(seconds * 1000).toLocaleString(labels.language, {
        dateStyle: "medium",
        timeStyle: "short",
      });
    expect(
      screen.getAllByText(labels.review + " " + local(expires)),
    ).toHaveLength(2);
    expect(screen.getByText(labels.submit)).toBeTruthy();
    expect(screen.getAllByText("owner · " + local(at))).toHaveLength(3);
    for (const action of [labels.started, labels.stopped, labels.handoff])
      expect(screen.getByText(action)).toBeTruthy();
    mounted.rerender(view(labels.language, "Inbox"));
    expect(screen.getByText("T-2 → worker")).toBeTruthy();
    expect(screen.getByText("Today")).toBeTruthy();
    expect(screen.getByText("Review")).toBeTruthy();
    expect(screen.getByText(labels.acknowledged)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: labels.acknowledge }));
    expect(save).toHaveBeenCalledWith("ack", { id: "m1" });
  });
});

// Keep this list exhaustive when the engine adds a permission.
const capabilities = {
  "Draft offline": ["Offline entwerfen", "Soạn nháp ngoại tuyến"],
  "Manual handoff": ["Manuelle Übergabe", "Bàn giao thủ công"],
  "Scheduled runs": ["Geplante Läufe", "Lượt chạy theo lịch"],
  "Shared memory": ["Gemeinsames Wissen", "Bộ nhớ chung"],
  "Role memory": ["Rollenwissen", "Bộ nhớ vai trò"],
  "Approve draft": ["Entwurf genehmigen", "Duyệt bản nháp"],
  "Record delivery": ["Zustellung dokumentieren", "Ghi nhận việc gửi"],
  "Local Git": ["Lokales Git", "Git cục bộ"],
  "Supervised drafting": ["Beaufsichtigter Entwurf", "Soạn thảo có giám sát"],
  "MCP echo": ["MCP-Echotest", "Kiểm tra phản hồi MCP"],
} satisfies Record<PermissionCapability, [string, string]>;

describe.each([
  {
    language: "de",
    index: 0,
    scope: "Bereich",
    task: "Aufgabe",
    engineering: "Lokale Git-Tickets",
    repo: "Repository-Ordner",
    preview: "Ticket prüfen",
    budget: "Budgetbereich",
    unknown: "Unbekannt",
    paused: "Budgetreservierungen pausiert",
    invalid: "Ungültige Systemzeit. Prüfen Sie Datum und Uhrzeit.",
    pages: "Seitennavigation",
    number: "Seitennummer",
    go: "Zur Seite",
    next: "Nächste Seite",
    previous: "Vorherige Seite",
    range: "Seite 2 von 2 · 51–51 von 51",
    back: "Zurück zur Seitennavigation",
  },
  {
    language: "vi",
    index: 1,
    scope: "Phạm vi",
    task: "Nhiệm vụ",
    engineering: "Phiếu Git cục bộ",
    repo: "Thư mục kho mã",
    preview: "Xem trước phiếu",
    budget: "Phạm vi ngân sách",
    unknown: "Không rõ",
    paused: "Tạm dừng giữ tiền",
    invalid: "Thời gian hệ thống không hợp lệ. Hãy kiểm tra ngày và giờ.",
    pages: "Phân trang",
    number: "Số trang",
    go: "Đến trang",
    next: "Trang sau",
    previous: "Trang trước",
    range: "Trang 2 trên 2 · 51–51 trên 51",
    back: "Quay lại phần chuyển trang",
  },
] as const)("secondary controls in $language", (labels) => {
  it("translates every permission and keeps the selected task and capability unchanged", async () => {
    const user = userEvent.setup();
    const save = vi.fn();
    const s = emptySnapshot();
    s.tasks = [taskFixture("T-1", "Local Git", "dev")];
    s.agents = [agentFixture("dev")];
    s.policy.capabilities = Object.keys(capabilities) as PermissionCapability[];
    render(
      <Locale.Provider value={labels.language}>
        <Permissions s={s} save={save} />
        <Engineering s={s} save={save} workspace="sample" />
      </Locale.Provider>,
    );
    const scope = screen.getByRole("combobox", { name: labels.scope });
    await user.selectOptions(
      scope,
      within(scope).getByRole("option", { name: labels.task }),
    );
    for (const names of Object.values(capabilities)) {
      expect(
        screen.getByRole("checkbox", { name: names[labels.index] }),
      ).toBeTruthy();
    }
    await user.click(
      screen.getByRole("checkbox", {
        name: capabilities["MCP echo"][labels.index],
      }),
    );
    expect(save).toHaveBeenCalledWith("permission", {
      scope: "task",
      id: "T-1",
      capability: "MCP echo",
      allow: "false",
      version: "0",
    });
    const git = within(screen.getByRole("group", { name: labels.engineering }));
    await user.selectOptions(
      git.getByRole("combobox", { name: labels.task }),
      "T-1",
    );
    expect(git.getByLabelText(labels.repo + " *")).toBeTruthy();
    expect(git.getByRole("button", { name: labels.preview })).toBeTruthy();
    expect(git.getByText("T-1 · Local Git · dev")).toBeTruthy();
    expect(save).toHaveBeenCalledOnce();
  });

  it("distinguishes paused, unknown and invalid-time spending states", () => {
    const s = emptySnapshot();
    s.spend = {
      configured: true,
      paused: true,
      currency: "EUR",
      month: "2026-01",
      roles: {},
      workspace: {
        monthly: "100",
        per_run: "10",
        known: "0",
        held: "100",
        remaining: "0",
        unknown: "1",
        spent: null,
        paused: true,
        alert: true,
        alert_percent: 80,
        exceeded_bound: false,
      },
    };
    const panel = () => (
      <Locale.Provider value={labels.language}>
        <Spending s={s} save={vi.fn()} />
      </Locale.Provider>
    );
    const view = render(panel());
    expect(screen.getByRole("combobox", { name: labels.budget })).toBeTruthy();
    expect(screen.getByRole("status").textContent).toContain(labels.paused);
    expect(screen.getByText(labels.unknown)).toBeTruthy();
    s.spend = { paused: true, error: "invalid time" };
    view.rerender(panel());
    expect(screen.getByRole("alert").textContent).toBe(labels.invalid);
  });

  it("names page controls, announces the visible range and restores keyboard focus", async () => {
    const user = userEvent.setup();
    render(
      <Locale.Provider value={labels.language}>
        <Pagination total={51} label={labels.task}>
          {(start, end) => (
            <span>
              {start}-{end}
            </span>
          )}
        </Pagination>
      </Locale.Provider>,
    );
    const controls = within(
      screen.getByRole("navigation", {
        name: labels.task + " · " + labels.pages,
      }),
    );
    expect(controls.getByRole("button", { name: labels.go })).toBeTruthy();
    await user.click(controls.getByRole("button", { name: labels.next }));
    expect(controls.getByRole("status").textContent).toBe(labels.range);
    await user.click(screen.getByRole("button", { name: labels.back }));
    expect(document.activeElement).toBe(
      controls.getByRole("spinbutton", { name: labels.number }),
    );
    await user.click(controls.getByRole("button", { name: labels.previous }));
    expect(screen.getByText("0-50")).toBeTruthy();
  });
});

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
