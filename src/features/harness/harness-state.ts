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

const STATE_LABELS: Record<HarnessState, string> = {
    idle: "空闲",
    thinking: "思考中",
    reading: "读取中",
    coding: "编写中",
    running_tool: "执行工具",
    subagent_juggle: "子代理协作",
    compacting: "压缩上下文",
    waiting_approval: "等待审批",
    done: "已完成",
    error: "出错",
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

export function harnessStateLabel(state: HarnessState): string {
    return STATE_LABELS[state] ?? state;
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
        && candidate.state in STATE_LABELS
        && typeof candidate.summary === "string"
        && typeof candidate.active_subagents === "number"
        && typeof candidate.active_sessions === "number";
}

export function formatHarnessStatus(snapshot: HarnessSnapshot): string {
    return `${harnessKindLabel(snapshot.harness)} · ${harnessStateLabel(snapshot.state)}`;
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
