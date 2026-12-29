// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { commands, events, type PetConfig_Serialize, type PetPowerStatus } from "@/lib/generated/ipc";
import { deferred } from "@/lib/chat/__tests__/harness";
import PetTab from "./PetTab";

vi.mock("@/lib/generated/ipc", () => ({
    commands: {
        getPetConfig: vi.fn(),
        savePetConfig: vi.fn(),
        getPetPowerStatus: vi.fn(),
    },
    events: {
        petWindowClosed: { listen: vi.fn(async () => vi.fn()) },
        petConfigUpdated: { listen: vi.fn(async () => vi.fn()) },
        petPowerStatusUpdated: { listen: vi.fn() },
    },
}));
vi.mock("react-i18next", () => ({
    useTranslation: () => ({
        t: (key: string, params?: { error?: string; fps?: number }) =>
            params?.error ? `${key}: ${params.error}` : params?.fps !== undefined ? `${key}:${params.fps}` : key,
    }),
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
const original: PetConfig_Serialize = {
    enabled: true, position_x: 100, position_y: 100, shortcut: "CmdOrCtrl+Shift+Space",
    model_url: null, model_scale: 1, render_fps: 60, window_width: 400, window_height: 400,
    idle_throttle_enabled: true, idle_fps: 18, battery_saver_enabled: true,
    fullscreen_behavior: "pause-and-hide",
};
const plugged: PetPowerStatus = { on_battery: false, fullscreen: false, auto_hidden: false };
let root: Root;
let host: HTMLDivElement;
let notifyPower: (status: PetPowerStatus) => void;

beforeEach(() => {
    vi.clearAllMocks();
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);
    vi.mocked(commands.getPetConfig).mockResolvedValue(original);
    vi.mocked(commands.savePetConfig).mockResolvedValue(null);
    vi.mocked(commands.getPetPowerStatus).mockResolvedValue(plugged);
    vi.mocked(events.petPowerStatusUpdated.listen).mockImplementation(async listener => {
        notifyPower = status => listener({ payload: status, event: "pet-power-status-updated", id: 2 });
        return () => {};
    });
});

afterEach(async () => {
    await act(async () => root.unmount());
    host.remove();
});

const render = () => act(async () => root.render(<PetTab isActive />));
const switchByLabel = (label: string) => host.querySelector<HTMLButtonElement>(`button[role="switch"][aria-label="${label}"]`)!;
const behaviorButton = (behavior: string) => host.querySelector<HTMLButtonElement>(`button[data-fullscreen-behavior="${behavior}"]`)!;

describe("PetTab adaptive power settings", () => {
    it("shows the idle FPS value in the description and persists toggles as complete config snapshots", async () => {
        await render();
        expect(host.textContent).toContain("settings.pet.idle_throttle_description:18");
        expect(switchByLabel("settings.pet.idle_throttle_label").getAttribute("aria-checked")).toBe("true");
        expect(switchByLabel("settings.pet.battery_saver_label").getAttribute("aria-checked")).toBe("true");

        await act(async () => switchByLabel("settings.pet.idle_throttle_label").click());
        expect(commands.savePetConfig).toHaveBeenLastCalledWith({ ...original, idle_throttle_enabled: false });
        expect(switchByLabel("settings.pet.idle_throttle_label").getAttribute("aria-checked")).toBe("false");

        await act(async () => switchByLabel("settings.pet.battery_saver_label").click());
        expect(commands.savePetConfig).toHaveBeenLastCalledWith({
            ...original, idle_throttle_enabled: false, battery_saver_enabled: false,
        });
        expect(switchByLabel("settings.pet.battery_saver_label").getAttribute("aria-checked")).toBe("false");
    });

    it("persists each fullscreen behavior and exposes the selected option", async () => {
        await render();
        expect(behaviorButton("pause-and-hide").getAttribute("aria-pressed")).toBe("true");
        expect(behaviorButton("throttle-only").getAttribute("aria-pressed")).toBe("false");
        expect(behaviorButton("ignore").getAttribute("aria-pressed")).toBe("false");

        await act(async () => behaviorButton("throttle-only").click());
        expect(commands.savePetConfig).toHaveBeenLastCalledWith({ ...original, fullscreen_behavior: "throttle-only" });
        expect(behaviorButton("throttle-only").getAttribute("aria-pressed")).toBe("true");
        expect(behaviorButton("pause-and-hide").getAttribute("aria-pressed")).toBe("false");

        await act(async () => behaviorButton("ignore").click());
        expect(commands.savePetConfig).toHaveBeenLastCalledWith({ ...original, fullscreen_behavior: "ignore" });
        expect(behaviorButton("ignore").getAttribute("aria-pressed")).toBe("true");

        // Clicking the already selected behavior does not write again.
        vi.mocked(commands.savePetConfig).mockClear();
        await act(async () => behaviorButton("ignore").click());
        expect(commands.savePetConfig).not.toHaveBeenCalled();
    });

    it("shows live power and fullscreen badges, including the temporary auto-hide badge", async () => {
        vi.mocked(commands.getPetPowerStatus).mockResolvedValueOnce({
            on_battery: true, fullscreen: false, auto_hidden: false,
        });
        await render();
        expect(host.querySelector("[data-power-badge]")?.getAttribute("data-power-badge")).toBe("battery");
        expect(host.querySelector("[data-fullscreen-badge]")?.getAttribute("data-fullscreen-badge")).toBe("inactive");
        expect(host.querySelector("[data-auto-hidden-badge]")).toBeNull();

        await act(async () => notifyPower({ on_battery: true, fullscreen: true, auto_hidden: true }));
        expect(host.querySelector("[data-fullscreen-badge]")?.getAttribute("data-fullscreen-badge")).toBe("active");
        expect(host.querySelector("[data-auto-hidden-badge]")).toBeTruthy();

        await act(async () => notifyPower(plugged));
        expect(host.querySelector("[data-power-badge]")?.getAttribute("data-power-badge")).toBe("ac");
        expect(host.querySelector("[data-fullscreen-badge]")?.getAttribute("data-fullscreen-badge")).toBe("inactive");
        expect(host.querySelector("[data-auto-hidden-badge]")).toBeNull();
    });

    it("rolls back an optimistic toggle and shows an error when saving fails", async () => {
        const attempt = deferred<null>();
        vi.mocked(commands.savePetConfig).mockReturnValueOnce(attempt.promise);
        await render();
        await act(async () => switchByLabel("settings.pet.idle_throttle_label").click());
        expect(switchByLabel("settings.pet.idle_throttle_label").getAttribute("aria-checked")).toBe("false");
        await act(async () => attempt.reject(new Error("disk full")));
        expect(host.querySelector('[role="alert"]')?.textContent).toBe("settings.pet.power_save_failed: disk full");
        expect(switchByLabel("settings.pet.idle_throttle_label").getAttribute("aria-checked")).toBe("true");
    });
});
