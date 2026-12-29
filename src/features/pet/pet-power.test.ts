// pattern: Functional Core
import { describe, expect, it } from "vitest";
import {
    BATTERY_ACTIVE_FPS_CAP,
    BATTERY_IDLE_FPS_CAP,
    DEFAULT_IDLE_FPS,
    DEFAULT_PET_POWER_SETTINGS,
    FULLSCREEN_THROTTLE_FPS,
    MAX_IDLE_FPS,
    MIN_IDLE_FPS,
    mergePetPowerSettings,
    normalizeFullscreenBehavior,
    normalizeIdleFps,
    readPetPowerSettings,
    readPetPowerStatus,
    resolvePetPowerFrame,
    type PetPowerFrameInput,
    type PetPowerSettings,
} from "./pet-power";

const baseInput: PetPowerFrameInput = {
    renderFps: 60,
    settings: { ...DEFAULT_PET_POWER_SETTINGS },
    onBattery: false,
    fullscreen: false,
    active: true,
    idle: false,
};

const resolve = (patch: Partial<PetPowerFrameInput> = {}) => resolvePetPowerFrame({ ...baseInput, ...patch });
const withSettings = (patch: Partial<PetPowerSettings>): PetPowerSettings => ({
    ...DEFAULT_PET_POWER_SETTINGS,
    ...patch,
});

describe("pet-power normalization", () => {
    it("clamps idle FPS to the safe 10..30 range", () => {
        expect(DEFAULT_IDLE_FPS).toBe(18);
        expect(normalizeIdleFps(1)).toBe(MIN_IDLE_FPS);
        expect(normalizeIdleFps(999)).toBe(MAX_IDLE_FPS);
        expect(normalizeIdleFps(18.4)).toBe(18);
        expect(normalizeIdleFps(Number.NaN)).toBe(DEFAULT_IDLE_FPS);
        expect(normalizeIdleFps(undefined)).toBe(DEFAULT_IDLE_FPS);
    });

    it("falls back to PauseAndHide for unknown fullscreen values", () => {
        expect(normalizeFullscreenBehavior("throttle-only")).toBe("throttle-only");
        expect(normalizeFullscreenBehavior("ignore")).toBe("ignore");
        expect(normalizeFullscreenBehavior("pause-and-hide")).toBe("pause-and-hide");
        expect(normalizeFullscreenBehavior("explode")).toBe("pause-and-hide");
        expect(normalizeFullscreenBehavior(undefined)).toBe("pause-and-hide");
    });

    it("reads partial config payloads without resetting previously observed settings", () => {
        const previous = withSettings({
            idleThrottleEnabled: false,
            idleFps: 24,
            batterySaverEnabled: false,
            fullscreenBehavior: "ignore",
        });
        expect(mergePetPowerSettings(previous, { model_scale: 1.2 })).toEqual(previous);
        expect(mergePetPowerSettings(previous, {
            idle_throttle_enabled: true,
            idle_fps: 5,
            battery_saver_enabled: true,
            fullscreen_behavior: "throttle-only",
        })).toEqual({
            idleThrottleEnabled: true,
            idleFps: MIN_IDLE_FPS,
            batterySaverEnabled: true,
            fullscreenBehavior: "throttle-only",
        });
        expect(readPetPowerSettings({})).toEqual(DEFAULT_PET_POWER_SETTINGS);
    });

    it("normalizes native power status payloads defensively", () => {
        expect(readPetPowerStatus({ on_battery: true, fullscreen: 1, auto_hidden: null })).toEqual({
            onBattery: true,
            fullscreen: false,
            autoHidden: false,
        });
        expect(readPetPowerStatus({ on_battery: true, fullscreen: true, auto_hidden: true })).toEqual({
            onBattery: true,
            fullscreen: true,
            autoHidden: true,
        });
        expect(readPetPowerStatus(undefined)).toEqual({ onBattery: false, fullscreen: false, autoHidden: false });
    });
});

describe("resolvePetPowerFrame", () => {
    it("suspends the stage for fullscreen + PauseAndHide regardless of power state", () => {
        expect(resolve({ fullscreen: true })).toEqual({ paused: true, fps: 0, mode: "paused" });
        expect(resolve({ fullscreen: true, onBattery: true, active: false, idle: true })).toEqual({
            paused: true,
            fps: 0,
            mode: "paused",
        });
    });

    it("caps fullscreen + ThrottleOnly at 5 FPS without hiding", () => {
        const settings = withSettings({ fullscreenBehavior: "throttle-only" });
        expect(resolve({ fullscreen: true, settings })).toEqual({
            paused: false,
            fps: FULLSCREEN_THROTTLE_FPS,
            mode: "fullscreen-throttle",
        });
        // Fullscreen throttle wins over the battery active cap.
        expect(resolve({
            fullscreen: true,
            onBattery: true,
            settings: withSettings({ fullscreenBehavior: "throttle-only", batterySaverEnabled: true }),
        }).fps).toBe(5);
        // Unlimited render FPS still gets the explicit 5 FPS cap.
        expect(resolve({ fullscreen: true, renderFps: 0, settings })).toMatchObject({
            paused: false,
            fps: 5,
            mode: "fullscreen-throttle",
        });
    });

    it("lets fullscreen + Ignore fall through to the normal power policy", () => {
        const settings = withSettings({ fullscreenBehavior: "ignore" });
        expect(resolve({ fullscreen: true, settings })).toEqual({ paused: false, fps: 60, mode: "active" });
        expect(resolve({ fullscreen: true, onBattery: true, settings })).toEqual({
            paused: false,
            fps: BATTERY_ACTIVE_FPS_CAP,
            mode: "battery-active",
        });
    });

    it("caps active and idle FPS on battery when the saver is enabled", () => {
        expect(resolve({ onBattery: true })).toEqual({
            paused: false,
            fps: BATTERY_ACTIVE_FPS_CAP,
            mode: "battery-active",
        });
        expect(resolve({ onBattery: true, renderFps: 24 })).toEqual({
            paused: false,
            fps: 24,
            mode: "battery-active",
        });
        expect(resolve({ onBattery: true, renderFps: 0 })).toEqual({
            paused: false,
            fps: BATTERY_ACTIVE_FPS_CAP,
            mode: "battery-active",
        });
        expect(resolve({ onBattery: true, active: false, idle: true })).toEqual({
            paused: false,
            fps: BATTERY_IDLE_FPS_CAP,
            mode: "battery-idle",
        });
        // min(idleFps, 15) also respects an idle FPS below 15.
        expect(resolve({
            onBattery: true,
            active: false,
            idle: true,
            settings: withSettings({ idleFps: 12 }),
        }).fps).toBe(12);
        // Idle only applies after the 10 second window; not yet idle uses the active cap.
        expect(resolve({ onBattery: true, active: false, idle: false })).toMatchObject({
            fps: 30,
            mode: "battery-active",
        });
    });

    it("keeps the battery active cap but drops idle throttling when idle limiting is disabled", () => {
        const settings = withSettings({ idleThrottleEnabled: false });
        expect(resolve({ onBattery: true, active: false, idle: true, settings })).toEqual({
            paused: false,
            fps: BATTERY_ACTIVE_FPS_CAP,
            mode: "battery-active",
        });
        expect(resolve({ active: false, idle: true, settings })).toEqual({
            paused: false,
            fps: 60,
            mode: "active",
        });
    });

    it("uses full render FPS when plugged in and drops to idle FPS after the idle window", () => {
        expect(resolve()).toEqual({ paused: false, fps: 60, mode: "active" });
        expect(resolve({ active: false, idle: false })).toEqual({ paused: false, fps: 60, mode: "active" });
        expect(resolve({ active: false, idle: true })).toEqual({ paused: false, fps: 18, mode: "idle" });
        expect(resolve({ renderFps: 24, active: false, idle: true })).toEqual({
            paused: false,
            fps: 18,
            mode: "idle",
        });
        expect(resolve({
            renderFps: 15,
            active: false,
            idle: true,
            settings: withSettings({ idleFps: 30 }),
        }).fps).toBe(15);
        // renderFps = 0 means unlimited; idle still applies the explicit idle limit.
        expect(resolve({ renderFps: 0, active: false, idle: true })).toEqual({
            paused: false,
            fps: 18,
            mode: "idle",
        });
        expect(resolve({ renderFps: 0 })).toEqual({ paused: false, fps: 0, mode: "active" });
    });

    it("ignores the idle flag while the pet is active and bypasses battery caps when the saver is off", () => {
        expect(resolve({ active: true, idle: true })).toEqual({ paused: false, fps: 60, mode: "active" });
        const settings = withSettings({ batterySaverEnabled: false });
        expect(resolve({ onBattery: true, settings })).toEqual({ paused: false, fps: 60, mode: "active" });
        expect(resolve({ onBattery: true, active: false, idle: true, settings })).toEqual({
            paused: false,
            fps: 18,
            mode: "idle",
        });
    });
});
