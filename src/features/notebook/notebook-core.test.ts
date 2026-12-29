// pattern: Functional Core
import { describe, expect, it } from "vitest";
import type { NotebookDay } from "@/lib/kokoro-bridge";
import { dayLevel, formatDate, monthCells, shiftMonth, taskCount, weekdayNames } from "./notebook-core";

const day = (patch: Partial<NotebookDay>): NotebookDay => ({
    date: "2026-12-01", chats: 0, tasks: {}, errors: 0, work_minutes: 0, touches: 0, ...patch,
});

describe("notebook calendar", () => {
    it("lays out months with weeks starting on Monday", () => {
        // 2026-12-01 is a Tuesday.
        const cells = monthCells("2026-12");
        expect(cells.slice(0, 3)).toEqual([null, "2026-12-01", "2026-12-02"]);
        expect(cells).toHaveLength(32);
        expect(monthCells("2028-02").pop()).toBe("2028-02-29");
        expect(shiftMonth("2026-12", 1)).toBe("2027-01");
        expect(shiftMonth("2026-01", -1)).toBe("2025-12");
        expect(weekdayNames("en")).toEqual(["M", "T", "W", "T", "F", "S", "S"]);
    });

    it("never moves a date across time zones", () => {
        expect(formatDate("2026-12-01", "en", { day: "numeric", month: "long" })).toBe("December 1");
    });

    it("grades how full a day was", () => {
        expect(dayLevel(undefined)).toBe(0);
        expect(dayLevel(day({}))).toBe(0);
        expect(dayLevel(day({ chats: 1 }))).toBe(1);
        expect(dayLevel(day({ tasks: { codex: 2, "claude-code": 2 } }))).toBe(2);
        expect(dayLevel(day({ chats: 100 }))).toBe(4);
        expect(taskCount(day({ tasks: { codex: 2, "claude-code": 1 } }))).toBe(3);
    });
});
