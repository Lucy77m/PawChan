// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { CompanionHomeStatus, NotebookView } from "@/lib/kokoro-bridge";
import * as bridge from "@/lib/kokoro-bridge";
import NotebookTab from "./NotebookTab";

vi.mock("react-i18next", async () => (await import("@/ui/locales/zh-test-translation")).mockChineseTranslation());
vi.mock("@/lib/kokoro-bridge", () => ({
    getKokoroErrorMessage: (error: unknown) => error instanceof Error ? error.message : String(error),
    getCompanionHome: vi.fn(), getNotebook: vi.fn(), getNotebookNote: vi.fn(async () => "旧纸条"),
    saveNotebookNote: vi.fn(async () => {}), openCompanionHome: vi.fn(async () => {}),
    setCompanionHomeConfig: vi.fn(), applyCompanionHomeChanges: vi.fn(), discardCompanionHomeEdits: vi.fn(),
}));
(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLDivElement;
let root: Root;
let status: CompanionHomeStatus;
const day = { date: "2026-12-28", chats: 12, tasks: { codex: 2 }, errors: 1, work_minutes: 45, touches: 3 };
const view: NotebookView = {
    today: "2026-12-29", days: [day],
    totals: {
        days: 1, chats: 12, tasks: 2, errors: 1, work_minutes: 45, touches: 3, busiest_day: day, favorite_harness: "codex",
        milestones: [{ kind: "first_day", count: 1, date: "2026-12-28" }, { kind: "chats", count: 10, date: "2026-12-28" }],
    },
};
const button = (text: string) => {
    const found = [...document.querySelectorAll("button")].filter(item => item.textContent === text || item.getAttribute("aria-label") === text).pop();
    if (!found) throw new Error(`no button: ${text}`);
    return found;
};
const click = (text: string) => act(async () => button(text).click());

beforeEach(async () => {
    vi.clearAllMocks();
    status = {
        config: { mirror_enabled: true, journal_enabled: true, mood_enabled: true, welcome_back_enabled: true, language: "zh" },
        folder: "/home/paw", soul: "synced", partner: "pending", fingerprint: "seen",
        changes: [{ kind: "edit_memory", id: 1, before: "喜欢猫", after: "喜欢狗", tier: "core" }],
    };
    vi.mocked(bridge.getCompanionHome).mockImplementation(async () => status);
    vi.mocked(bridge.setCompanionHomeConfig).mockImplementation(async (_, config) => (status = { ...status, config }));
    vi.mocked(bridge.getNotebook).mockResolvedValue(view);
    host = document.body.appendChild(document.createElement("div"));
    root = createRoot(host);
    await act(async () => root.render(<NotebookTab characterId="paw" />));
});
afterEach(() => { act(() => root.unmount()); host.remove(); });

it("shows a day and keeps the note the user writes for it", async () => {
    expect(host.textContent).toContain("安静的一天");
    await click("2026年12月28日");
    for (const text of ["聊了 12 句", "Codex 完成了 2 个任务", "一起工作了 45 分钟", "摸摸戳戳 3 次", "翻开第一页"]) {
        expect(host.textContent).toContain(text);
    }
    const note = host.querySelector("textarea")!;
    expect(note.value).toBe("旧纸条");
    await act(async () => {
        Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!.call(note, "新纸条");
        note.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await click("保存小纸条");
    expect(bridge.saveNotebookNote).toHaveBeenCalledExactlyOnceWith("paw", "2026-12-28", "新纸条");
    expect(button("2026年12月30日").disabled).toBe(true);
});

it("applies exactly the edits it showed and reports failures", async () => {
    expect(host.querySelector("del")?.textContent).toBe("喜欢猫");
    expect(host.querySelector("ins")?.textContent).toBe("喜欢狗");
    vi.mocked(bridge.applyCompanionHomeChanges).mockResolvedValueOnce({ applied: 0, failed: ["embedding failed"] });
    await click("应用改动");
    expect(bridge.applyCompanionHomeChanges).toHaveBeenCalledExactlyOnceWith("paw", "seen");
    expect(host.querySelector('[role="alert"]')?.textContent).toContain("embedding failed");
});

it("restores files only after a confirmation", async () => {
    await click("还原文件");
    expect(bridge.discardCompanionHomeEdits).not.toHaveBeenCalled();
    expect(document.body.textContent).toContain("带日期的副本");
    await click("还原文件");
    expect(bridge.discardCompanionHomeEdits).toHaveBeenCalledExactlyOnceWith("paw");
});

it("changes one switch without touching the others", async () => {
    await click("在本地保存一份可读的副本");
    expect(bridge.setCompanionHomeConfig).toHaveBeenCalledExactlyOnceWith("paw", { ...status.config, mirror_enabled: false });
    expect(host.textContent).not.toContain("/home/paw");
});
