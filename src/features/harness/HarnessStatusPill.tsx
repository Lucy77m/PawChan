// pattern: Imperative Shell
import type { CSSProperties } from "react";
import type { HarnessState } from "@/lib/generated/ipc";
import { harnessKindLabel, harnessStateLabel, type HarnessSnapshot } from "./harness-state";

const STATE_COLORS: Record<HarnessState, string> = {
    idle: "rgba(255,255,255,0.45)",
    thinking: "#8ab4ff",
    reading: "#7fd1ff",
    coding: "#7ee0a6",
    running_tool: "#ffd479",
    subagent_juggle: "#c69bff",
    compacting: "#9fb0c8",
    waiting_approval: "#ff9d6c",
    done: "#7ee0a6",
    error: "#ff6b7a",
};

const pillStyle: CSSProperties = {
    position: "absolute",
    top: "10px",
    left: "50%",
    transform: "translateX(-50%)",
    zIndex: 55,
    display: "flex",
    alignItems: "center",
    gap: "6px",
    maxWidth: "calc(100% - 24px)",
    padding: "5px 12px",
    borderRadius: "999px",
    background: "rgba(15, 15, 25, 0.86)",
    border: "1px solid rgba(255,255,255,0.14)",
    color: "#fff",
    fontSize: "11px",
    lineHeight: 1.4,
    whiteSpace: "nowrap",
    pointerEvents: "none",
    overflow: "hidden",
    backdropFilter: "blur(12px)",
};

export default function HarnessStatusPill({ snapshot }: { snapshot: HarnessSnapshot | null }) {
    if (!snapshot || snapshot.state === "idle") return null;
    const summary = snapshot.summary.trim();
    return (
        <div data-harness-state={snapshot.state} style={pillStyle}>
            <span style={{
                width: "7px",
                height: "7px",
                borderRadius: "50%",
                background: STATE_COLORS[snapshot.state] ?? "#fff",
                flexShrink: 0,
            }} />
            <span style={{ fontWeight: 600 }}>{harnessKindLabel(snapshot.harness)}</span>
            <span style={{ opacity: 0.72 }}>{harnessStateLabel(snapshot.state)}</span>
            {snapshot.active_subagents > 0 && (
                <span style={{ opacity: 0.72 }}>×{snapshot.active_subagents}</span>
            )}
            {summary && (
                <span style={{
                    opacity: 0.85,
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    maxWidth: "170px",
                }}>
                    {summary}
                </span>
            )}
        </div>
    );
}
