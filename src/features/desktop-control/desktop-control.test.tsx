// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { commands, events } from "@/lib/generated/ipc";
import { DesktopConfirmCard, useDesktopConfirmation } from "./DesktopConfirmCard";
import { agentDesktopConfig } from "./preset";

vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const card = { approval_request_id: "req-1", tool: "desktop_click", server_name: "agent-desktop", arguments: "ref: @e5" };

function Host() {
    const desktop = useDesktopConfirmation();
    return desktop.card ? <DesktopConfirmCard card={desktop.card} onAnswer={desktop.answer} /> : null;
}

describe("desktop control", () => {
    let container: HTMLDivElement;
    let root: Root;

    beforeEach(() => {
        container = document.createElement("div");
        document.body.appendChild(container);
        root = createRoot(container);
        vi.spyOn(events.chatTurnTool, "listen").mockResolvedValue(() => {});
        vi.spyOn(events.chatTurnFinish, "listen").mockResolvedValue(() => {});
        vi.spyOn(commands, "listDesktopConfirmations").mockResolvedValue([card]);
    });

    afterEach(() => {
        act(() => root.unmount());
        container.remove();
        vi.restoreAllMocks();
    });

    test("the preset only looks unless control is switched on", () => {
        expect(agentDesktopConfig(false).args).toEqual(["mcp", "--read-only"]);
        expect(agentDesktopConfig(true).args).toEqual(["mcp"]);
    });

    test.each([
        ["allow", "approveToolApproval"],
        ["deny", "rejectToolApproval"],
    ] as const)("shows what will run and answers %s once", async (action, command) => {
        const answer = vi.spyOn(commands, command).mockResolvedValue(null);
        await act(async () => root.render(<Host />));
        expect(container.textContent).toContain("desktop_click");
        expect(container.querySelector("pre")?.textContent).toBe("ref: @e5");

        await act(async () => container.querySelector<HTMLButtonElement>(`[data-action="${action}"]`)!.click());
        expect(answer).toHaveBeenCalledOnce();
        expect(vi.mocked(answer).mock.calls[0]?.[0]).toBe("req-1");
        expect(container.querySelector("[data-desktop-confirm-card]")).toBeNull();
    });
});
