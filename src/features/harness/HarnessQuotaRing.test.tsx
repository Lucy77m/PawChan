// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { HarnessQuotaSnapshot_Serialize } from "@/lib/generated/ipc";
import HarnessQuotaRing from "./HarnessQuotaRing";

vi.mock("react-i18next", async () => (await import("@/ui/locales/zh-test-translation")).mockChineseTranslation());

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

const balance: HarnessQuotaSnapshot_Serialize = {
    harness: "deepseek-harness",
    provider: "deepseek",
    model_name: null,
    kind: "balance",
    remaining: 42.5,
    limit: null,
    unit: "CNY",
    resets_at: null,
    label: "DeepSeek",
    updated_at: "2026-12-29T09:00:00.000Z",
};

beforeEach(() => {
    container = document.createElement("div");
    document.body.append(container);
    root = createRoot(container);
});

afterEach(() => {
    act(() => root.unmount());
    container.remove();
});

describe("HarnessQuotaRing", () => {
    it("renders nothing without quota reports", () => {
        act(() => root.render(<HarnessQuotaRing quotas={[]} visible />));
        expect(container.querySelector("[data-quota-ring]")).toBeNull();
    });

    it("renders balance and quota rings with hover visibility", () => {
        act(() => root.render(
            <HarnessQuotaRing quotas={[balance]} activeHarness="deepseek-harness" visible={false} />,
        ));
        const ring = container.querySelector<HTMLElement>("[data-quota-ring]");
        expect(ring).toBeTruthy();
        expect(ring?.dataset.quotaRing).toBe("balance");
        expect(ring?.style.opacity).toBe("0");
        expect(ring?.textContent).toContain("DeepSeek");
        expect(ring?.textContent).toContain("余额 ¥42.5");
        expect(ring?.textContent).toContain("¥42.5");

        act(() => root.render(
            <HarnessQuotaRing
                quotas={[{ ...balance, kind: "quota", remaining: 25, limit: 100, unit: "requests", label: null }]}
                activeHarness="deepseek-harness"
                visible
            />,
        ));
        const quotaRing = container.querySelector<HTMLElement>("[data-quota-ring]");
        expect(quotaRing?.dataset.quotaRing).toBe("quota");
        expect(quotaRing?.dataset.quotaLow).toBe("false");
        expect(quotaRing?.style.opacity).toBe("1");
        expect(quotaRing?.textContent).toContain("25%");
    });

    it("marks low quotas for attention", () => {
        act(() => root.render(
            <HarnessQuotaRing
                quotas={[{ ...balance, kind: "quota", remaining: 5, limit: 100, unit: "requests", resets_at: "tomorrow" }]}
                visible
            />,
        ));
        const ring = container.querySelector<HTMLElement>("[data-quota-ring]");
        expect(ring?.dataset.quotaLow).toBe("true");
        expect(ring?.querySelector("[data-quota-reset]")?.textContent).toBe("重置于 tomorrow");
        expect(ring?.getAttribute("aria-label")).toContain("剩余 5 / 100 requests");
    });
});
