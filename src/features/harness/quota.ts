// pattern: Functional Core
import type { TFunction } from "i18next";
import type { HarnessKind, HarnessQuotaSnapshot_Serialize } from "@/lib/generated/ipc";

export type QuotaSnapshot = HarnessQuotaSnapshot_Serialize;

const CURRENCY_SYMBOLS: Record<string, string> = {
    USD: "$",
    CNY: "¥",
    RMB: "¥",
    EUR: "€",
    GBP: "£",
    JPY: "¥",
    KRW: "₩",
};

export function isQuotaSnapshot(value: unknown): value is QuotaSnapshot {
    if (!value || typeof value !== "object") return false;
    const candidate = value as Partial<QuotaSnapshot>;
    return typeof candidate.provider === "string"
        && (candidate.kind === "quota" || candidate.kind === "balance")
        && typeof candidate.remaining === "number"
        && Number.isFinite(candidate.remaining)
        && typeof candidate.unit === "string";
}

/** Normalizes the Specta-generated nullable number into a finite value. */
export function quotaRemaining(quota: QuotaSnapshot): number {
    return typeof quota.remaining === "number" && Number.isFinite(quota.remaining)
        ? quota.remaining
        : 0;
}

/** Remaining fraction in `[0, 1]`, or `null` for balances without a limit. */
export function quotaRatio(quota: QuotaSnapshot): number | null {
    if (typeof quota.limit !== "number" || !Number.isFinite(quota.limit) || quota.limit <= 0) {
        return null;
    }
    return Math.max(0, Math.min(1, quotaRemaining(quota) / quota.limit));
}

export function isQuotaLow(quota: QuotaSnapshot): boolean {
    const ratio = quotaRatio(quota);
    return ratio !== null && ratio <= 0.2;
}

export function selectPrimaryQuota(
    quotas: ReadonlyArray<QuotaSnapshot>,
    activeHarness?: HarnessKind | null,
): QuotaSnapshot | null {
    if (quotas.length === 0) return null;
    if (activeHarness) {
        const matching = quotas.find((quota) => quota.harness === activeHarness);
        if (matching) return matching;
    }
    // A low allowance keeps the ring on screen, so it must be the one shown.
    return quotas.find(isQuotaLow) ?? quotas[0] ?? null;
}

function compactNumber(value: number): string {
    const absolute = Math.abs(value);
    if (absolute >= 1_000_000_000) return `${(value / 1_000_000_000).toFixed(1).replace(/\.0$/, "")}B`;
    if (absolute >= 1_000_000) return `${(value / 1_000_000).toFixed(1).replace(/\.0$/, "")}M`;
    if (absolute >= 10_000) return `${(value / 1_000).toFixed(1).replace(/\.0$/, "")}k`;
    if (absolute >= 100) return value.toFixed(0);
    return value.toFixed(2).replace(/\.?0+$/, "");
}

function currencySymbol(unit: string): string | null {
    const normalized = unit.trim().toUpperCase();
    return CURRENCY_SYMBOLS[normalized] ?? (normalized === "¥" || normalized === "$" || normalized === "€" || normalized === "£" ? normalized : null);
}

export function formatQuotaAmount(quota: QuotaSnapshot): string {
    const symbol = currencySymbol(quota.unit);
    const amount = compactNumber(quotaRemaining(quota));
    return symbol ? `${symbol}${amount}` : `${amount} ${quota.unit}`;
}

/** Short text placed inside the ring: percentage for quotas, amount for balances. */
export function formatQuotaBadge(quota: QuotaSnapshot): string {
    const ratio = quotaRatio(quota);
    if (ratio !== null) return `${Math.round(ratio * 100)}%`;
    const symbol = currencySymbol(quota.unit);
    if (symbol) {
        const compact = compactNumber(quotaRemaining(quota));
        return `${symbol}${compact}`;
    }
    return compactNumber(quotaRemaining(quota));
}

export function formatQuotaDetail(quota: QuotaSnapshot, t: TFunction): string {
    const amount = formatQuotaAmount(quota);
    if (quota.kind === "balance") return t("petStatus.quota.balance", { amount });
    if (typeof quota.limit === "number" && quota.limit > 0) {
        const symbol = currencySymbol(quota.unit);
        // The unit is named once, after the limit, so the pair stays short.
        return t("petStatus.quota.remaining_of", {
            amount: symbol ? amount : compactNumber(quotaRemaining(quota)),
            limit: symbol ? `${symbol}${compactNumber(quota.limit)}` : `${compactNumber(quota.limit)} ${quota.unit}`,
        });
    }
    return t("petStatus.quota.remaining", { amount });
}

export function formatQuotaReset(quota: QuotaSnapshot, t: TFunction): string | null {
    const reset = quota.resets_at?.trim();
    if (!reset) return null;
    const date = new Date(reset);
    const time = Number.isNaN(date.getTime())
        ? reset
        : date.toLocaleString(undefined, { month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" });
    return t("petStatus.quota.resets", { time });
}

export function formatQuotaTitle(quota: QuotaSnapshot, t: TFunction): string {
    const title = quota.label?.trim() || quota.provider || quota.harness;
    return [title, formatQuotaDetail(quota, t), formatQuotaReset(quota, t)].filter(Boolean).join(" · ");
}

export function quotaRingColor(quota: QuotaSnapshot): string {
    const ratio = quotaRatio(quota);
    if (ratio === null) return quota.kind === "balance" ? "#8ab4ff" : "#7ee0a6";
    if (ratio <= 0.1) return "#ff6b7a";
    if (ratio <= 0.25) return "#ffd479";
    return "#7ee0a6";
}
