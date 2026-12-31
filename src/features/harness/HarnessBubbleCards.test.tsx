// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { PendingApproval } from "@/lib/generated/ipc";
import { HarnessApprovalCard, HarnessStatusCard } from "./HarnessBubbleCards";

vi.mock("react-i18next", async () => (await import("@/ui/locales/zh-test-translation")).mockChineseTranslation());

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
    container = document.createElement("div");
    document.body.append(container);
    root = createRoot(container);
    onTestFinished(() => {
        act(() => root.unmount());
        container.remove();
    });
});

function approval(overrides: Partial<PendingApproval> = {}): PendingApproval {
    return {
        id: "approval-1",
        harness: "claude-code",
        session_id: "sess-1",
        tool_name: "Bash",
        summary: "Bash: cargo test",
        detail: "{\"command\":\"cargo test\"}",
        timeout_secs: 120,
        created_at: new Date().toISOString(),
        ...overrides,
    };
}

describe("harness bubble cards", () => {
    it("renders harness status with localized labels", async () => {
        await act(async () => {
            root.render(<HarnessStatusCard snapshot={{
                harness: "codex",
                session_id: "s1",
                model_name: "gpt-5",
                state: "coding",
                summary: "Editing main.rs",
                active_subagents: 0,
                timestamp: "2026-12-29T09:00:00Z",
                active_sessions: 1,
            }} />);
        });
        expect(container.textContent).toContain("Codex");
        expect(container.textContent).toContain("编写中");
        expect(container.textContent).toContain("Editing main.rs");
        expect(container.textContent).toContain("gpt-5");
    });

    it("emits allow and deny decisions from the approval card", async () => {
        const onResolve = vi.fn();
        await act(async () => {
            root.render(<HarnessApprovalCard approval={approval()} onResolve={onResolve} />);
        });
        const allow = container.querySelector<HTMLButtonElement>("[data-action='allow']")!;
        const deny = container.querySelector<HTMLButtonElement>("[data-action='deny']")!;
        expect(container.textContent).toContain("Bash");
        expect(container.textContent).toContain("请求审批");
        await act(async () => allow.click());
        expect(onResolve).toHaveBeenCalledWith(true);
        await act(async () => deny.click());
        expect(onResolve).toHaveBeenCalledWith(false);
    });

    it("disables approval actions after the countdown expires", async () => {
        const onResolve = vi.fn();
        await act(async () => {
            root.render(<HarnessApprovalCard approval={approval({ timeout_secs: 0 })} onResolve={onResolve} />);
        });
        const allow = container.querySelector<HTMLButtonElement>("[data-action='allow']")!;
        expect(allow.disabled).toBe(true);
        expect(container.textContent).toContain("已超时");
    });

    it("keeps counting down from the request time after the bubble reloads", async () => {
        const created_at = new Date(Date.now() - 90_000).toISOString();
        await act(async () => {
            root.render(<HarnessApprovalCard approval={approval({ created_at, timeout_secs: 120 })} onResolve={vi.fn()} />);
        });
        const allow = container.querySelector<HTMLButtonElement>("[data-action='allow']")!;
        expect(allow.disabled).toBe(false);
        expect(container.querySelector("time")!.textContent).toBe("30s");
    });

    it("treats an approval older than its timeout as expired", async () => {
        const created_at = new Date(Date.now() - 300_000).toISOString();
        await act(async () => {
            root.render(<HarnessApprovalCard approval={approval({ created_at, timeout_secs: 120 })} onResolve={vi.fn()} />);
        });
        expect(container.querySelector<HTMLButtonElement>("[data-action='allow']")!.disabled).toBe(true);
        expect(container.textContent).toContain("已超时");
    });
});
