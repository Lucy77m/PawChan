// pattern: Functional Core
import type {
    HarnessKind,
    HarnessState,
    HarnessStateSnapshot_Serialize,
} from "@/lib/generated/ipc";

export type HarnessSnapshot = HarnessStateSnapshot_Serialize;

const KIND_LABELS: Record<HarnessKind, string> = {
    "claude-code": "Claude Code",
    "codex": "Codex",
    "antigravity": "Antigravity",
    "deepseek-harness": "DeepSeek Harness",
    "openclaw": "OpenClaw",
    "hermes": "Hermes",
    "cursor": "Cursor",
    "opencode": "OpenCode",
};

// Cue names shared by the default Kokoro cue profile and VRM preset aliases.
const STATE_CUES: Record<HarnessState, string> = {
    idle: "calm",
    thinking: "listening",
    reading: "listening",
    coding: "listening",
    running_tool: "listening",
    subagent_juggle: "listening",
    compacting: "calm",
    waiting_approval: "concerned",
    done: "encouraging",
    error: "concerned",
};

export function harnessKindLabel(kind: HarnessKind | null | undefined): string {
    if (!kind) return "Harness";
    return KIND_LABELS[kind] ?? kind;
}

/** Translation key of the state's name. */
export function harnessStateKey(state: HarnessState): string {
    return `petStatus.states.${state}`;
}

export function harnessStateCue(state: HarnessState): string {
    return STATE_CUES[state] ?? "calm";
}

export function isHarnessActiveState(state: HarnessState): boolean {
    return state !== "idle" && state !== "done" && state !== "error";
}

export function isHarnessSnapshot(value: unknown): value is HarnessSnapshot {
    if (!value || typeof value !== "object") return false;
    const candidate = value as Partial<HarnessSnapshot>;
    return typeof candidate.state === "string"
        && candidate.state in STATE_CUES
        && typeof candidate.summary === "string"
        && typeof candidate.active_subagents === "number"
        && typeof candidate.active_sessions === "number";
}

export function formatApprovalCountdown(remainingSeconds: number): string {
    const clamped = Math.max(0, Math.ceil(remainingSeconds));
    if (clamped >= 60) {
        const minutes = Math.floor(clamped / 60);
        const seconds = clamped % 60;
        return `${minutes}m ${seconds.toString().padStart(2, "0")}s`;
    }
    return `${clamped}s`;
}
