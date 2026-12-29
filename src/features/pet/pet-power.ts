// pattern: Functional Core
//! Pure three-tier adaptive frame policy for the desktop pet window.
//!
//! - Fullscreen + `pause-and-hide` → suspend the stage (`0 FPS`).
//! - Fullscreen + `throttle-only` → cap at `5 FPS` without hiding.
//! - On battery with saver enabled → active capped at `30 FPS`, idle capped at
//!   `min(idleFps, 15)` after the 10 second idle window.
//! - Plugged in → active uses `renderFps`; idle drops to `min(renderFps, idleFps)`.

export const PET_IDLE_DELAY_MS = 10_000;
export const MIN_IDLE_FPS = 10;
export const MAX_IDLE_FPS = 30;
export const DEFAULT_IDLE_FPS = 18;
export const BATTERY_ACTIVE_FPS_CAP = 30;
export const BATTERY_IDLE_FPS_CAP = 15;
export const FULLSCREEN_THROTTLE_FPS = 5;

export type FullscreenBehavior = "pause-and-hide" | "throttle-only" | "ignore";
export const FULLSCREEN_BEHAVIORS: readonly FullscreenBehavior[] = [
    "pause-and-hide",
    "throttle-only",
    "ignore",
];

export interface PetPowerSettings {
    idleThrottleEnabled: boolean;
    idleFps: number;
    batterySaverEnabled: boolean;
    fullscreenBehavior: FullscreenBehavior;
}

export const DEFAULT_PET_POWER_SETTINGS: Readonly<PetPowerSettings> = Object.freeze({
    idleThrottleEnabled: true,
    idleFps: DEFAULT_IDLE_FPS,
    batterySaverEnabled: true,
    fullscreenBehavior: "pause-and-hide",
});

/** Shape of the optional power fields on `PetConfig` / `pet-config-updated`. */
export interface PetPowerConfigLike {
    idle_throttle_enabled?: unknown;
    idle_fps?: unknown;
    battery_saver_enabled?: unknown;
    fullscreen_behavior?: unknown;
    [key: string]: unknown;
}

export interface PetPowerStatusLike {
    on_battery?: unknown;
    fullscreen?: unknown;
    auto_hidden?: unknown;
}

export interface PetPowerStatus {
    onBattery: boolean;
    fullscreen: boolean;
    autoHidden: boolean;
}

export function normalizeIdleFps(value: unknown): number {
    if (typeof value !== "number" || !Number.isFinite(value)) return DEFAULT_IDLE_FPS;
    return Math.min(MAX_IDLE_FPS, Math.max(MIN_IDLE_FPS, Math.round(value)));
}

export function normalizeFullscreenBehavior(value: unknown): FullscreenBehavior {
    return FULLSCREEN_BEHAVIORS.includes(value as FullscreenBehavior)
        ? value as FullscreenBehavior
        : DEFAULT_PET_POWER_SETTINGS.fullscreenBehavior;
}

/** Merge a partial IPC payload with previously observed settings. */
export function mergePetPowerSettings(
    previous: PetPowerSettings,
    config: PetPowerConfigLike | null | undefined,
): PetPowerSettings {
    return {
        idleThrottleEnabled: typeof config?.idle_throttle_enabled === "boolean"
            ? config.idle_throttle_enabled
            : previous.idleThrottleEnabled,
        idleFps: typeof config?.idle_fps === "number"
            ? normalizeIdleFps(config.idle_fps)
            : previous.idleFps,
        batterySaverEnabled: typeof config?.battery_saver_enabled === "boolean"
            ? config.battery_saver_enabled
            : previous.batterySaverEnabled,
        fullscreenBehavior: config?.fullscreen_behavior === undefined
            ? previous.fullscreenBehavior
            : normalizeFullscreenBehavior(config.fullscreen_behavior),
    };
}

export function readPetPowerSettings(config: PetPowerConfigLike | null | undefined): PetPowerSettings {
    return mergePetPowerSettings({ ...DEFAULT_PET_POWER_SETTINGS }, config);
}

/** Normalize the native status event/command payload. Unknown values mean plugged-in windowed. */
export function readPetPowerStatus(value: unknown): PetPowerStatus {
    const status = value && typeof value === "object" ? value as PetPowerStatusLike : {};
    return {
        onBattery: status.on_battery === true,
        fullscreen: status.fullscreen === true,
        autoHidden: status.auto_hidden === true,
    };
}

export type PetPowerFrameMode =
    | "paused"
    | "fullscreen-throttle"
    | "battery-idle"
    | "battery-active"
    | "idle"
    | "active";

export interface PetPowerFrameInput {
    renderFps: number;
    settings: PetPowerSettings;
    onBattery: boolean;
    fullscreen: boolean;
    /** Interaction, speech, streaming, drag/resize/chat/menu or an active Harness. */
    active: boolean;
    /** The inactive window has lasted for the full 10 second idle delay. */
    idle: boolean;
}

export interface PetPowerFrame {
    /** Suspend the avatar stage entirely (no render loop at all). */
    paused: boolean;
    /** Frame limit for the renderer; `0` only while paused or when base is unlimited. */
    fps: number;
    mode: PetPowerFrameMode;
}

/**
 * `maxFps` uses `0` for "unlimited", so a cap must never treat `0` as `min(0, cap)`.
 * When base is unlimited, the active cap itself becomes the effective limit.
 */
function capped(base: number, cap: number): number {
    return base > 0 ? Math.min(base, cap) : cap;
}

export function resolvePetPowerFrame(input: PetPowerFrameInput): PetPowerFrame {
    const settings: PetPowerSettings = {
        ...DEFAULT_PET_POWER_SETTINGS,
        ...input.settings,
        idleFps: normalizeIdleFps(input.settings.idleFps),
        fullscreenBehavior: normalizeFullscreenBehavior(input.settings.fullscreenBehavior),
    };
    const base = Number.isFinite(input.renderFps) && input.renderFps > 0
        ? Math.round(input.renderFps)
        : 0;
    const isIdle = input.idle && !input.active;

    if (input.fullscreen) {
        if (settings.fullscreenBehavior === "pause-and-hide") {
            return { paused: true, fps: 0, mode: "paused" };
        }
        if (settings.fullscreenBehavior === "throttle-only") {
            return {
                paused: false,
                fps: capped(base, FULLSCREEN_THROTTLE_FPS),
                mode: "fullscreen-throttle",
            };
        }
    }

    if (input.onBattery && settings.batterySaverEnabled) {
        if (isIdle && settings.idleThrottleEnabled) {
            return {
                paused: false,
                fps: capped(base, Math.min(settings.idleFps, BATTERY_IDLE_FPS_CAP)),
                mode: "battery-idle",
            };
        }
        return {
            paused: false,
            fps: capped(base, BATTERY_ACTIVE_FPS_CAP),
            mode: "battery-active",
        };
    }

    if (isIdle && settings.idleThrottleEnabled) {
        return {
            paused: false,
            fps: capped(base, settings.idleFps),
            mode: "idle",
        };
    }

    return { paused: false, fps: base, mode: "active" };
}
