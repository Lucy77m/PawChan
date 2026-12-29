// pattern: Imperative Shell
import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import type { HarnessKind } from "@/lib/generated/ipc";
import {
    formatQuotaBadge,
    formatQuotaDetail,
    formatQuotaReset,
    formatQuotaTitle,
    isQuotaLow,
    quotaRatio,
    quotaRingColor,
    selectPrimaryQuota,
    type QuotaSnapshot,
} from "./quota";

const RING_SIZE = 44;
const RING_RADIUS = 17;
const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;

const containerStyle: CSSProperties = {
    position: "absolute",
    right: "12px",
    bottom: "12px",
    zIndex: 56,
    display: "flex",
    alignItems: "center",
    gap: "6px",
    pointerEvents: "none",
    transition: "opacity 180ms ease, transform 180ms ease",
};

export default function HarnessQuotaRing({
    quotas,
    activeHarness,
    visible,
}: {
    quotas: ReadonlyArray<QuotaSnapshot>;
    activeHarness?: HarnessKind | null;
    visible: boolean;
}) {
    const { t } = useTranslation();
    const quota = selectPrimaryQuota(quotas, activeHarness);
    if (!quota) return null;
    const ratio = quotaRatio(quota);
    const low = isQuotaLow(quota);
    const color = quotaRingColor(quota);
    const badge = formatQuotaBadge(quota);
    const title = formatQuotaTitle(quota, t);
    const reset = formatQuotaReset(quota, t);
    const ringLabel = quota.label?.trim() || quota.provider || quota.harness;
    const dashOffset = ratio === null
        ? 0
        : RING_CIRCUMFERENCE * (1 - ratio);

    return (
        <div
            data-quota-ring={quota.kind}
            data-quota-low={low ? "true" : "false"}
            data-quota-harness={quota.harness}
            aria-label={title}
            role="status"
            style={{
                ...containerStyle,
                opacity: visible ? 1 : 0,
                transform: visible ? "translateY(0)" : "translateY(4px)",
            }}
        >
            <div style={{
                display: "flex",
                flexDirection: "column",
                alignItems: "flex-end",
                gap: "1px",
                padding: "4px 8px",
                borderRadius: "12px",
                background: "var(--paw-surface)",
                border: "1px solid var(--paw-line)",
                color: "var(--paw-text)",
                maxWidth: "150px",
            }}>
                <span style={{
                    fontSize: "10px",
                    lineHeight: 1.25,
                    opacity: 0.62,
                    whiteSpace: "nowrap",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    maxWidth: "132px",
                }}>
                    {ringLabel}
                </span>
                <span style={{
                    fontSize: "11px",
                    lineHeight: 1.25,
                    fontWeight: 600,
                    textAlign: "right",
                    overflowWrap: "anywhere",
                    color: low ? "var(--paw-danger)" : "var(--paw-text)",
                }}>
                    {formatQuotaDetail(quota, t)}
                </span>
                {reset && (
                    <span data-quota-reset style={{ fontSize: "10px", lineHeight: 1.25, opacity: 0.62, textAlign: "right" }}>
                        {reset}
                    </span>
                )}
            </div>
            <div style={{
                position: "relative",
                width: `${RING_SIZE}px`,
                height: `${RING_SIZE}px`,
                flexShrink: 0,
            }}>
                <svg width={RING_SIZE} height={RING_SIZE} viewBox={`0 0 ${RING_SIZE} ${RING_SIZE}`}>
                    <circle
                        cx={RING_SIZE / 2}
                        cy={RING_SIZE / 2}
                        r={RING_RADIUS}
                        fill="var(--paw-surface)"
                        stroke="var(--paw-line)"
                        strokeWidth={4}
                    />
                    <circle
                        cx={RING_SIZE / 2}
                        cy={RING_SIZE / 2}
                        r={RING_RADIUS}
                        fill="none"
                        stroke={color}
                        strokeWidth={4}
                        strokeLinecap="round"
                        strokeDasharray={RING_CIRCUMFERENCE}
                        strokeDashoffset={dashOffset}
                        transform={`rotate(-90 ${RING_SIZE / 2} ${RING_SIZE / 2})`}
                        style={{ transition: "stroke-dashoffset 320ms ease, stroke 180ms ease" }}
                    />
                </svg>
                <span style={{
                    position: "absolute",
                    inset: 0,
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    color: "var(--paw-text)",
                    fontSize: badge.length > 4 ? "8px" : "10px",
                    fontWeight: 600,
                    fontVariantNumeric: "tabular-nums",
                    lineHeight: 1,
                }}>
                    {badge}
                </span>
            </div>
        </div>
    );
}
