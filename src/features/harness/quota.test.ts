// pattern: Functional Core
import { describe, expect, it } from "vitest";
import {
    formatQuotaBadge,
    formatQuotaDetail,
    formatQuotaTitle,
    isQuotaLow,
    isQuotaSnapshot,
    quotaRatio,
    quotaRingColor,
    selectPrimaryQuota,
    type QuotaSnapshot,
} from "./quota";

function quota(overrides: Partial<QuotaSnapshot> = {}): QuotaSnapshot {
    return {
        harness: "deepseek-harness",
        provider: "deepseek",
        model_name: "deepseek-v4-pro",
        kind: "balance",
        remaining: 42.5,
        limit: null,
        unit: "CNY",
        resets_at: null,
        label: "DeepSeek 余额",
        updated_at: "2026-12-29T09:00:00.000Z",
        ...overrides,
    };
}

describe("harness quota helpers", () => {
    it("validates quota snapshots", () => {
        expect(isQuotaSnapshot(quota())).toBe(true);
        expect(isQuotaSnapshot(null)).toBe(false);
        expect(isQuotaSnapshot({ ...quota(), remaining: Number.NaN })).toBe(false);
        expect(isQuotaSnapshot({ ...quota(), kind: "unknown" })).toBe(false);
    });

    it("computes ratio, low threshold and ring color for quotas and balances", () => {
        const usage = quota({ kind: "quota", remaining: 74, limit: 100, unit: "requests", label: null });
        expect(quotaRatio(usage)).toBeCloseTo(0.74);
        expect(isQuotaLow(usage)).toBe(false);
        expect(quotaRingColor(usage)).toBe("#7ee0a6");

        const low = quota({ kind: "quota", remaining: 15, limit: 100 });
        expect(isQuotaLow(low)).toBe(true);
        expect(quotaRingColor(low)).toBe("#ffd479");

        const critical = quota({ kind: "quota", remaining: 5, limit: 100 });
        expect(quotaRingColor(critical)).toBe("#ff6b7a");

        const balance = quota();
        expect(quotaRatio(balance)).toBeNull();
        expect(isQuotaLow(balance)).toBe(false);
        expect(quotaRingColor(balance)).toBe("#8ab4ff");
    });

    it("formats badges, details and titles", () => {
        const usage = quota({ kind: "quota", remaining: 80, limit: 100, unit: "requests", label: null });
        expect(formatQuotaBadge(usage)).toBe("80%");
        expect(formatQuotaDetail(usage)).toBe("剩余 80 requests / 100 requests");

        const balance = quota();
        expect(formatQuotaBadge(balance)).toBe("¥42.5");
        expect(formatQuotaDetail(balance)).toBe("余额 ¥42.5");
        expect(formatQuotaTitle(balance)).toBe("DeepSeek 余额 · 余额 ¥42.5");

        const usd = quota({ remaining: 12.345, unit: "USD", label: "API" });
        expect(formatQuotaDetail(usd)).toBe("余额 $12.35");

        const credits = quota({ remaining: 1_250_000, unit: "tokens", kind: "quota", limit: 5_000_000 });
        expect(formatQuotaBadge(credits)).toBe("25%");
        expect(formatQuotaDetail(credits)).toBe("剩余 1.3M tokens / 5M tokens");
    });

    it("prefers the active harness and falls back to the most recent entry", () => {
        const claude = quota({ harness: "claude-code", provider: "anthropic", kind: "quota", remaining: 30, limit: 100 });
        const deepseek = quota();
        expect(selectPrimaryQuota([claude, deepseek], "claude-code")).toBe(claude);
        expect(selectPrimaryQuota([claude, deepseek], "codex")).toBe(claude);
        expect(selectPrimaryQuota([], "codex")).toBeNull();
    });
});
