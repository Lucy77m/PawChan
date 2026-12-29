// pattern: Functional Core
import type { NotebookDay } from "@/lib/kokoro-bridge";

const pad = (value: number) => String(value).padStart(2, "0");

export function monthOf(date: string): string {
    return date.slice(0, 7);
}

export function shiftMonth(month: string, by: number): string {
    const [year, index] = month.split("-").map(Number);
    const shifted = new Date(Date.UTC(year, index - 1 + by, 1));
    return `${shifted.getUTCFullYear()}-${pad(shifted.getUTCMonth() + 1)}`;
}

/** Dates of one month, led by empty cells so that weeks start on Monday. */
export function monthCells(month: string): (string | null)[] {
    const [year, index] = month.split("-").map(Number);
    const lead = (new Date(Date.UTC(year, index - 1, 1)).getUTCDay() + 6) % 7;
    const length = new Date(Date.UTC(year, index, 0)).getUTCDate();
    return [
        ...Array<null>(lead).fill(null),
        ...Array.from({ length }, (_, day) => `${month}-${pad(day + 1)}`),
    ];
}

/** Localized names of Monday to Sunday. 2024-01-01 was a Monday. */
export function weekdayNames(language: string): string[] {
    const format = new Intl.DateTimeFormat(language, { weekday: "narrow", timeZone: "UTC" });
    return Array.from({ length: 7 }, (_, day) => format.format(Date.UTC(2024, 0, 1 + day)));
}

export function formatDate(date: string, language: string, options: Intl.DateTimeFormatOptions): string {
    return new Intl.DateTimeFormat(language, { ...options, timeZone: "UTC" })
        .format(new Date(`${date}T00:00:00Z`));
}

export function taskCount(day: NotebookDay | undefined): number {
    return Object.values(day?.tasks ?? {}).reduce<number>((sum, count) => sum + (count ?? 0), 0);
}

/** How full a day was, from 0 (nothing) to 4, for the calendar shade. */
export function dayLevel(day: NotebookDay | undefined): number {
    if (!day) return 0;
    const score = day.chats + taskCount(day) * 3 + day.work_minutes / 10 + day.touches / 5;
    if (score <= 0) return 0;
    return score < 5 ? 1 : score < 15 ? 2 : score < 40 ? 3 : 4;
}
