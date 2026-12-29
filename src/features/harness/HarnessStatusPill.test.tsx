// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import HarnessStatusPill from "./HarnessStatusPill";
import type { HarnessSnapshot } from "./harness-state";

vi.mock("react-i18next", async () => (await import("@/ui/locales/zh-test-translation")).mockChineseTranslation());
(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLDivElement;
let root: Root;
beforeEach(() => { host = document.createElement("div"); root = createRoot(host); });
afterEach(() => act(() => root.unmount()));

const snapshot = (state: HarnessSnapshot["state"]): HarnessSnapshot => ({
    harness: "claude-code", session_id: "s", model_name: null, state, summary: "Editing main.rs",
    active_subagents: 0, timestamp: "", active_sessions: 1,
});
const worried = { kind: "worried", harness: "claude-code", errors: 3, minutes: 0, expires_at: 0 } as const;

it("stays small at rest and explains itself on hover", async () => {
    await act(async () => root.render(<HarnessStatusPill snapshot={snapshot("coding")} mood={worried} />));
    expect(host.textContent).toBe("编写中");
    await act(async () => root.render(<HarnessStatusPill snapshot={snapshot("coding")} mood={worried} expanded />));
    expect(host.textContent).toContain("Claude Code · 编写中");
    expect(host.textContent).toContain("Editing main.rs");
    expect(host.textContent).toContain("有点担心 · Claude Code 连续报错 3 次");
});

it("shows a mood after the work has stopped, and nothing without one", async () => {
    await act(async () => root.render(<HarnessStatusPill snapshot={snapshot("idle")} mood={worried} />));
    expect(host.textContent).toBe("有点担心");
    await act(async () => root.render(<HarnessStatusPill snapshot={snapshot("idle")} />));
    expect(host.textContent).toBe("");
});
