// pattern: Functional Core
import { describe, expect, it } from "vitest";
import {
    formatApprovalCountdown,
    harnessKindLabel,
    harnessStateCue,
    harnessStateKey,
    isHarnessActiveState,
    isHarnessSnapshot,
} from "./harness-state";

describe("harness state helpers", () => {
    it("maps states to labels and avatar cues", () => {
        expect(harnessKindLabel("claude-code")).toBe("Claude Code");
        expect(harnessKindLabel("deepseek-harness")).toBe("DeepSeek Harness");
        expect(harnessKindLabel(null)).toBe("Harness");
        expect(harnessStateKey("waiting_approval")).toBe("petStatus.states.waiting_approval");
        expect(harnessStateCue("thinking")).toBe("listening");
        expect(harnessStateCue("waiting_approval")).toBe("concerned");
        expect(harnessStateCue("done")).toBe("encouraging");
        expect(harnessStateCue("error")).toBe("concerned");
    });

    it("distinguishes active work from passive states", () => {
        expect(isHarnessActiveState("coding")).toBe(true);
        expect(isHarnessActiveState("waiting_approval")).toBe(true);
        expect(isHarnessActiveState("done")).toBe(false);
        expect(isHarnessActiveState("error")).toBe(false);
        expect(isHarnessActiveState("idle")).toBe(false);
    });

    it("validates snapshots", () => {
        const snapshot = {
            harness: "claude-code" as const,
            session_id: "s1",
            model_name: "deepseek-v4-pro",
            state: "coding" as const,
            summary: "Editing src/main.rs",
            active_subagents: 0,
            timestamp: "2026-12-29T09:00:00Z",
            active_sessions: 1,
        };
        expect(isHarnessSnapshot(snapshot)).toBe(true);
        expect(isHarnessSnapshot(null)).toBe(false);
        expect(isHarnessSnapshot({ state: "bogus" })).toBe(false);
    });

    it("formats approval countdowns", () => {
        expect(formatApprovalCountdown(42.2)).toBe("43s");
        expect(formatApprovalCountdown(0)).toBe("0s");
        expect(formatApprovalCountdown(125)).toBe("2m 05s");
    });
});
