// pattern: Imperative Shell
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { PendingApproval } from "@/lib/generated/ipc";
import {
    formatApprovalCountdown,
    harnessKindLabel,
    harnessStateKey,
    type HarnessSnapshot,
} from "./harness-state";

/** The last seconds of an approval stand out. */
const URGENT_SECS = 10;

/** Approval deadline relative to the request time, so a reloaded card keeps the real countdown. */
function approvalDeadline(approval: PendingApproval, now: number): number {
    const requested = Date.parse(approval.created_at);
    const startedAt = Number.isFinite(requested) ? Math.min(requested, now) : now;
    return startedAt + approval.timeout_secs * 1000;
}

function approvalRemaining(approval: PendingApproval, now: number): number {
    return Math.max(0, Math.ceil((approvalDeadline(approval, now) - now) / 1000));
}

export function HarnessStatusCard({ snapshot }: { snapshot: HarnessSnapshot }) {
    const { t } = useTranslation();
    const summary = snapshot.summary.trim();
    const meta = [
        snapshot.model_name?.trim(),
        snapshot.active_subagents > 0 ? t("petStatus.subagents", { count: snapshot.active_subagents }) : null,
        snapshot.active_sessions > 1 ? t("petStatus.sessions", { count: snapshot.active_sessions }) : null,
    ].filter(Boolean).join(" · ");
    return (
        <div data-harness-status-card={snapshot.state} className="paw-surface paw-card">
            <div className="paw-card-head"><span>{harnessKindLabel(snapshot.harness)}</span></div>
            <div className="paw-card-body">
                <div className="paw-title">{t(harnessStateKey(snapshot.state))}</div>
                {summary && <div className="paw-clamp">{summary}</div>}
                {meta && <div className="paw-meta">{meta}</div>}
            </div>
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
    const { t } = useTranslation();
    const [remaining, setRemaining] = useState(() => approvalRemaining(approval, Date.now()));

    useEffect(() => {
        const deadline = approvalDeadline(approval, Date.now());
        const update = () => {
            setRemaining(Math.max(0, Math.ceil((deadline - Date.now()) / 1000)));
        };
        update();
        const id = window.setInterval(update, 250);
        return () => window.clearInterval(id);
    }, [approval.id, approval.created_at, approval.timeout_secs]);

    const expired = remaining <= 0;
    const disabled = resolving || expired;
    const urgent = remaining <= URGENT_SECS ? "paw-urgent" : undefined;
    const progress = approval.timeout_secs > 0
        ? Math.max(0, Math.min(1, remaining / approval.timeout_secs))
        : 0;

    return (
        <div data-harness-approval-card={approval.id} role="group" aria-label={t("petStatus.approval.title")}
            className="paw-surface paw-card">
            <div className="paw-card-head">
                <span>{harnessKindLabel(approval.harness)}</span>
                <time className={urgent}>
                    {expired ? t("petStatus.approval.expired") : formatApprovalCountdown(remaining)}
                </time>
            </div>
            <div className="paw-card-body">
                <div>
                    <span className="paw-title">{t("petStatus.approval.title")}</span>{" "}
                    <span className="paw-tool">{approval.tool_name}</span>
                </div>
                {approval.summary.trim() && <div className={approval.detail.trim() ? "paw-clamp paw-one-line" : "paw-clamp"}>{approval.summary}</div>}
                {approval.detail.trim() && <pre className="paw-detail" tabIndex={0}>{approval.detail}</pre>}
                <div className="paw-countdown"><i className={urgent} style={{ width: `${progress * 100}%` }} /></div>
                <div className="paw-choices">
                    <button type="button" data-action="deny" disabled={disabled} onClick={() => onResolve(false)}>
                        {t("petStatus.approval.deny")}
                    </button>
                    <button type="button" data-action="allow" disabled={disabled} onClick={() => onResolve(true)}>
                        {t("petStatus.approval.allow")}
                    </button>
                </div>
            </div>
        </div>
    );
}
