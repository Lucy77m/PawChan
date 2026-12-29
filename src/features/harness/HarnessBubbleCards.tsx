// pattern: Imperative Shell
import { useEffect, useState, type CSSProperties } from "react";
import type { PendingApproval } from "@/lib/generated/ipc";
import {
    formatApprovalCountdown,
    harnessKindLabel,
    harnessStateLabel,
    type HarnessSnapshot,
} from "./harness-state";

const cardStyle: CSSProperties = {
    position: "relative",
    maxWidth: "290px",
    width: "100%",
    background: "rgba(15, 15, 25, 0.92)",
    color: "#fff",
    borderRadius: "16px",
    fontSize: "13px",
    lineHeight: 1.55,
    backdropFilter: "blur(12px)",
    border: "1px solid rgba(255,255,255,0.15)",
    overflow: "visible",
    pointerEvents: "auto",
    textAlign: "left",
};

const headerStyle: CSSProperties = {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    gap: "8px",
    padding: "8px 14px 4px",
    fontSize: "11px",
    color: "rgba(255,255,255,0.48)",
    borderBottom: "1px solid rgba(255,255,255,0.08)",
    borderRadius: "16px 16px 0 0",
};

const bodyStyle: CSSProperties = {
    padding: "8px 14px 12px",
    wordBreak: "break-word",
};

function CardTail() {
    return (
        <div style={{
            position: "absolute",
            bottom: "-8px",
            left: "50%",
            transform: "translateX(-50%)",
            width: 0,
            height: 0,
            borderLeft: "8px solid transparent",
            borderRight: "8px solid transparent",
            borderTop: "8px solid rgba(15, 15, 25, 0.92)",
            zIndex: 1,
        }} />
    );
}

export function HarnessStatusCard({ snapshot }: { snapshot: HarnessSnapshot }) {
    const summary = snapshot.summary.trim();
    const meta = [
        snapshot.model_name?.trim(),
        snapshot.active_subagents > 0 ? `子代理 ×${snapshot.active_subagents}` : null,
        snapshot.active_sessions > 1 ? `会话 ×${snapshot.active_sessions}` : null,
    ].filter(Boolean).join(" · ");
    return (
        <div data-harness-status-card={snapshot.state} style={cardStyle}>
            <div style={headerStyle}>
                <span>PawChan · {harnessKindLabel(snapshot.harness)}</span>
                <span>{harnessStateLabel(snapshot.state)}</span>
            </div>
            <div style={bodyStyle}>
                <div style={{ fontWeight: 600, fontSize: "13px" }}>
                    {harnessStateLabel(snapshot.state)}
                </div>
                {summary && (
                    <div style={{
                        marginTop: "2px",
                        color: "rgba(255,255,255,0.82)",
                        overflow: "hidden",
                        display: "-webkit-box",
                        WebkitLineClamp: 2,
                        WebkitBoxOrient: "vertical",
                    }}>
                        {summary}
                    </div>
                )}
                {meta && (
                    <div style={{ marginTop: "6px", fontSize: "11px", color: "rgba(255,255,255,0.42)" }}>
                        {meta}
                    </div>
                )}
            </div>
            <CardTail />
        </div>
    );
}

export function HarnessApprovalCard({
    approval,
    onResolve,
    resolving = false,
}: {
    approval: PendingApproval;
    onResolve: (allow: boolean) => void;
    resolving?: boolean;
}) {
    const [remaining, setRemaining] = useState(() => Math.max(0, Math.ceil(approval.timeout_secs)));

    useEffect(() => {
        const deadline = Date.now() + approval.timeout_secs * 1000;
        const update = () => {
            setRemaining(Math.max(0, Math.ceil((deadline - Date.now()) / 1000)));
        };
        update();
        const id = window.setInterval(update, 250);
        return () => window.clearInterval(id);
    }, [approval.id, approval.timeout_secs]);

    const expired = remaining <= 0;
    const disabled = resolving || expired;
    const progress = approval.timeout_secs > 0
        ? Math.max(0, Math.min(1, remaining / approval.timeout_secs))
        : 0;

    return (
        <div data-harness-approval-card={approval.id} style={cardStyle}>
            <div style={headerStyle}>
                <span>PawChan · {harnessKindLabel(approval.harness)}</span>
                <span style={{ color: remaining <= 10 ? "#ff9d6c" : undefined }}>
                    {expired ? "已超时" : formatApprovalCountdown(remaining)}
                </span>
            </div>
            <div style={bodyStyle}>
                <div style={{ display: "flex", alignItems: "center", gap: "6px", flexWrap: "wrap" }}>
                    <span style={{
                        fontFamily: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
                        fontSize: "11px",
                        padding: "1px 6px",
                        borderRadius: "6px",
                        background: "rgba(255,255,255,0.12)",
                        border: "1px solid rgba(255,255,255,0.14)",
                    }}>
                        {approval.tool_name}
                    </span>
                    <span style={{ fontWeight: 600, fontSize: "12px" }}>请求审批</span>
                </div>
                {approval.summary.trim() && (
                    <div style={{
                        marginTop: "5px",
                        color: "rgba(255,255,255,0.86)",
                        maxHeight: "38px",
                        overflow: "hidden",
                    }}>
                        {approval.summary}
                    </div>
                )}
                {approval.detail.trim() && (
                    <pre style={{
                        margin: "6px 0 0",
                        padding: "6px 8px",
                        maxHeight: "48px",
                        overflow: "auto",
                        fontFamily: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
                        fontSize: "11px",
                        lineHeight: 1.4,
                        color: "rgba(255,255,255,0.68)",
                        background: "rgba(255,255,255,0.06)",
                        borderRadius: "8px",
                        whiteSpace: "pre-wrap",
                        wordBreak: "break-all",
                    }}>
                        {approval.detail}
                    </pre>
                )}
                <div style={{ marginTop: "8px", height: "3px", borderRadius: "999px", background: "rgba(255,255,255,0.1)", overflow: "hidden" }}>
                    <div style={{
                        width: `${progress * 100}%`,
                        height: "100%",
                        background: remaining <= 10 ? "#ff9d6c" : "rgba(255,255,255,0.45)",
                        transition: "width 0.25s linear",
                    }} />
                </div>
                <div style={{ marginTop: "10px", display: "flex", justifyContent: "flex-end", gap: "8px" }}>
                    <button
                        type="button"
                        data-action="deny"
                        disabled={disabled}
                        onClick={() => onResolve(false)}
                        style={{
                            padding: "5px 12px",
                            borderRadius: "9px",
                            border: "1px solid rgba(255,255,255,0.14)",
                            background: "rgba(255,255,255,0.1)",
                            color: "#fff",
                            fontSize: "12px",
                            cursor: disabled ? "default" : "pointer",
                            opacity: disabled ? 0.45 : 1,
                        }}
                    >
                        Deny
                    </button>
                    <button
                        type="button"
                        data-action="allow"
                        disabled={disabled}
                        onClick={() => onResolve(true)}
                        style={{
                            padding: "5px 12px",
                            borderRadius: "9px",
                            border: "1px solid rgba(126,224,166,0.55)",
                            background: "rgba(126,224,166,0.2)",
                            color: "#d9ffe8",
                            fontSize: "12px",
                            cursor: disabled ? "default" : "pointer",
                            opacity: disabled ? 0.45 : 1,
                        }}
                    >
                        Allow
                    </button>
                </div>
            </div>
            <CardTail />
        </div>
    );
}
