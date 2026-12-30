// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { commands, events, type WorkshopObject } from "@/lib/generated/ipc";
import PetFeeding from "./PetFeeding";
import { PROFILES, alphaAt, pickWeather, spawn } from "./weather";
import { bookTitle, localDate, momentText, spineHue } from "./workshop-core";

vi.mock("react-i18next", () => ({
    useTranslation: () => ({ t: (key: string) => key }),
}));

type Drop = (event: { payload: { type: string; paths: string[] } }) => void;
let drop: Drop = () => {};
vi.mock("@tauri-apps/api/webview", () => ({
    getCurrentWebview: () => ({
        onDragDropEvent: async (handler: Drop) => {
            drop = handler;
            return () => {};
        },
    }),
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const book: WorkshopObject = {
    id: "1", kind: "book", source: "harness", title: "claude-code", group: "claude-code",
    slot: 0, created_at: 0,
};

describe("bookshelf names", () => {
    const t = (key: string, options?: Record<string, unknown>) =>
        `${key}:${String(options?.title ?? options?.subject ?? "")}`;

    test("names harness books after the harness and dreams after their subject", () => {
        expect(bookTitle(book, t)).toBe("Claude Code");
        expect(bookTitle({ ...book, source: "fed", title: "notes.md" }, t)).toBe("notes.md");
        expect(momentText({ kind: "revisit", object: book }, t)).toBe("workshop.revisit:Claude Code");
        expect(momentText({ kind: "dream", object: { ...book, kind: "dream", source: "dream", template: 2 } }, t))
            .toBe("workshop.dream.d2:Claude Code");
        expect(spineHue(book)).toBe(spineHue({ ...book, id: "2" }));
        expect(localDate(new Date(2026, 0, 5, 12).getTime() / 1000)).toBe("2026-01-05");
    });
});

describe("feeding the pet", () => {
    let container: HTMLDivElement;
    let root: Root;
    const onFeed = vi.fn(async () => {});

    beforeEach(async () => {
        onFeed.mockClear();
        container = document.createElement("div");
        document.body.appendChild(container);
        root = createRoot(container);
        vi.spyOn(commands, "inspectFeeding").mockImplementation(async (path) => ({
            path,
            name: path.split("/").pop()!,
            kind: path.endsWith(".txt") ? "text" : path.endsWith(".zip") ? "character" : "unsupported",
        }));
        await act(async () => root.render(<PetFeeding busy={false} onFeed={onFeed} />));
    });

    afterEach(() => {
        act(() => root.unmount());
        container.remove();
        vi.restoreAllMocks();
    });

    const dropFile = (path: string) => act(async () => drop({ payload: { type: "drop", paths: [path] } }));
    const press = (action: string) =>
        act(async () => container.querySelector<HTMLButtonElement>(`[data-action="${action}"]`)!.click());

    test("reads nothing until the person agrees", async () => {
        const read = vi.spyOn(commands, "readFeedingText")
            .mockResolvedValue({ name: "a.txt", content: "hello", truncated: false });
        await dropFile("/x/a.txt");
        expect(read).not.toHaveBeenCalled();
        await press("deny");
        expect(read).not.toHaveBeenCalled();
        expect(onFeed).not.toHaveBeenCalled();

        await dropFile("/x/a.txt");
        await press("allow");
        expect(onFeed).toHaveBeenCalledExactlyOnceWith("feeding.prompt.text\n\nhello");
    });

    test("sends packages to the import wizard and refuses the rest", async () => {
        const show = vi.spyOn(events.showMainWindow, "emit").mockResolvedValue();
        const request = vi.spyOn(events.communityImportRequested, "emit").mockResolvedValue();
        await dropFile("/x/girl.zip");
        await press("allow");
        expect(show).toHaveBeenCalledOnce();
        expect(request).toHaveBeenCalledExactlyOnceWith("/x/girl.zip");

        await dropFile("/x/tool.exe");
        expect(container.querySelector("[data-feeding-card]")).toBeNull();
        expect(container.querySelector("[data-feeding-notice]")?.textContent).toBe("feeding.unsupported");
        expect(onFeed).not.toHaveBeenCalled();
    });
});

describe("memory weather", () => {
    const noon = new Date(2026, 0, 5, 12);

    test("follows the night first, then the mood, then steady work", () => {
        expect(pickWeather(new Date(2026, 0, 5, 23, 45), "worried", null)).toBe("stars");
        expect(pickWeather(new Date(2026, 0, 5, 4, 59), null, null)).toBe("stars");
        expect(pickWeather(noon, "worried", "coding")).toBe("rain");
        expect(pickWeather(noon, "proud", "coding")).toBe("warm");
        expect(pickWeather(noon, "caring", null)).toBe("fog");
        expect(pickWeather(noon, null, "coding")).toBe("gentle");
        expect(pickWeather(noon, null, "idle")).toBe("clear");
    });

    test("keeps particles faint and inside their lives", () => {
        const particle = spawn(PROFILES.rain, 200, 300, () => 0.5);
        expect(particle.x).toBe(100);
        expect(alphaAt({ ...particle, age: 0 })).toBe(0);
        expect(alphaAt({ ...particle, age: particle.life / 2 })).toBeCloseTo(160 / 255);
        expect(alphaAt({ ...particle, age: particle.life })).toBe(0);
    });
});
