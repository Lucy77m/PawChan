// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, onTestFinished, vi } from "vitest";
import { PhysicalSize } from "@tauri-apps/api/dpi";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { deferred } from "@/lib/chat/__tests__/harness";
import type { Live2DViewerProps } from "@/features/live2d/Live2DViewer";
import { APP_SETTING_KEYS } from "@/lib/app-settings";
import * as distributionModule from "@/lib/distribution";
import { BUILTIN_LIVE2D_MODEL_PATH } from "@/features/live2d/live2d-model-url";
import { DEFAULT_VRM_MODEL_ID, type PetConfig_Serialize } from "@/lib/generated/ipc";
import PetWindow from "./PetWindow";

const win = vi.hoisted(() => ({
    isVisible: vi.fn(async () => true),
    outerPosition: vi.fn(async () => ({ x: 10, y: 10 })),
    setPosition: vi.fn(async () => {}),
    setResizable: vi.fn(async () => {}),
    onResized: vi.fn<(handler: (event: { payload: PhysicalSize }) => void) => Promise<() => void>>(),
    scaleFactor: vi.fn(async () => 2),
}));
vi.mock("react-i18next", async () => (await import("@/ui/locales/zh-test-translation")).mockChineseTranslation());
let viewer: Live2DViewerProps;
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => win, PhysicalPosition: vi.fn() }));
vi.mock("@tauri-apps/api/core", async original => ({ ...await original<typeof import("@tauri-apps/api/core")>(), invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}), emit: vi.fn(async () => {}) }));
vi.mock("../features/live2d/Live2DViewerLoader", () => ({ default: (props: Live2DViewerProps) => { viewer = props; return null; } }));
vi.mock("../features/vrm/VrmViewer", () => ({
    default: ({ modelId, gazeTracking, maxFps, idle, onLoadError }: {
        modelId: string; gazeTracking?: boolean; maxFps?: number; idle?: boolean; onLoadError: (error: Error) => void;
    }) => <button data-vrm={modelId} data-gaze={gazeTracking} data-max-fps={maxFps} data-idle={String(Boolean(idle))}
        onClick={() => onLoadError(new Error("missing"))} />,
}));
vi.mock("../core/services", () => ({ audioPlayer: { isPlaying: false, onPlayStateChange: () => () => {} }, ttsService: { init: vi.fn(), cleanup: vi.fn() } }));
const sendPetMessage = vi.hoisted(() => vi.fn<(text: string) => Promise<void>>());
vi.mock("../features/pet/usePetChat", () => ({ usePetChat: () => ({ isStreaming: false, sendMessage: sendPetMessage }) }));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
let config: PetConfig_Serialize;
let root: Root;
let container: HTMLDivElement;

beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    container = document.createElement("div");
    document.body.append(container);
    root = createRoot(container);
    config = {
        enabled: true, window_width: 0, window_height: 0, position_x: 100, position_y: 100,
        shortcut: "CmdOrCtrl+Shift+Space", model_url: null, model_scale: 1, render_fps: 30,
        idle_throttle_enabled: true, idle_fps: 18, battery_saver_enabled: true,
        fullscreen_behavior: "pause-and-hide",
    };
    win.onResized.mockResolvedValue(() => {});
    vi.mocked(invoke).mockImplementation(async (command, args) => {
        if (command === "get_pet_config") return { ...config };
        if (command === "save_pet_config") config = (args as { config: PetConfig_Serialize }).config;
        return null;
    });
});
afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.clearAllMocks();
    vi.useRealTimers();
});

async function toggleResize() {
    for (const type of ["mousedown", "mouseup"]) {
        await act(async () => { document.dispatchEvent(new MouseEvent(type, { button: 2, clientX: 80, clientY: 90 })); });
    }
    const button = container.querySelector("button")!;
    expect(button.textContent).toMatch(/调整窗口大小|退出调整大小模式/);
    await act(async () => button.click());
}

it("throttles idle frames after 10 seconds and restores configured FPS on interaction", async () => {
    config.render_fps = 60;
    await act(async () => root.render(<PetWindow />));
    expect(viewer?.maxFps).toBe(60);
    await act(async () => { await vi.advanceTimersByTimeAsync(10_000); });
    expect(viewer?.maxFps).toBe(18);
    await toggleResize();
    expect(viewer?.maxFps).toBe(60);
});

async function openResize() {
    await act(async () => root.render(<PetWindow />));
    await toggleResize();
    const handler = win.onResized.mock.calls[0][0];
    return (width: number, height: number) => act(async () => handler({ payload: new PhysicalSize(width, height) }));
}

const tick = () => act(async () => { await vi.advanceTimersByTimeAsync(200); });
const saved = () => vi.mocked(invoke).mock.calls.filter(([name]) => name === "save_pet_config");

const savedModel = (modelPath: string, revision = 1) => ({
    revision, runtime: { live2d_model: { source: "library", model_id: modelPath } },
});

it("keeps quick toggles warm and releases the hidden stage until the native window returns", async () => {
    const mock = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation((command, ...rest) => command === "get_committed_character_runtime"
        ? Promise.resolve({ revision: 1, runtime: { vrm_model: DEFAULT_VRM_MODEL_ID } }) : mock(command, ...rest));
    await act(async () => root.render(<PetWindow />));
    const stage = () => container.querySelector("[data-vrm]");
    const original = stage();
    expect(original).toBeTruthy();
    const event = "pet-config-updated";
    const listener = vi.mocked(listen).mock.calls.find(([name]) => name === event)![1];
    const update = async (visible: boolean) => {
        win.isVisible.mockResolvedValueOnce(visible);
        await act(async () => listener({ event, payload: config, id: 1 }));
    };
    await update(false);
    expect(stage()?.closest("[hidden]")).toBeTruthy();
    await act(async () => { await vi.advanceTimersByTimeAsync(4000); });
    await update(true);
    await act(async () => { await vi.advanceTimersByTimeAsync(2000); });
    expect(stage()).toBe(original);
    expect(stage()?.closest("[hidden]")).toBeNull();
    const old = deferred<boolean>();
    win.isVisible.mockReturnValueOnce(old.promise);
    await act(async () => listener({ event, payload: config, id: 2 }));
    await update(false);
    await act(async () => old.resolve(true));
    await act(async () => { await vi.advanceTimersByTimeAsync(5100); });
    expect(stage()).toBeNull();
    await update(true);
    expect(stage()).toBeTruthy();
    expect(stage()).not.toBe(original);
});

it.each(["steam", "community"] as const)("restores, repairs and switches a %s pet VRM", async channel => {
    const steam = channel === "steam";
    const policy = vi.spyOn(distributionModule, "distribution", "get").mockReturnValue({
        channel, allowCustomLive2d: !steam, allowJailbreak: !steam, restrictExplicitContent: steam,
    });
    const id = "a".repeat(64);
    const mock = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation((command, ...rest) => command === "get_committed_character_runtime"
        ? Promise.resolve({ revision: 1, runtime: { vrm_model: id } }) : mock(command, ...rest));
    const broadcast = async (event: string, payload: unknown) => {
        const listener = vi.mocked(listen).mock.calls.find(([name]) => name === event)![1];
        await act(async () => listener({ event, payload, id: 2 }));
    };
    try {
        await act(async () => root.render(<PetWindow />));
        const vrm = () => container.querySelector<HTMLButtonElement>("[data-vrm]");
        expect(vrm()?.dataset.vrm).toBe(id);
        await act(async () => vrm()!.click());
        expect(vrm()?.dataset.vrm).toBe(DEFAULT_VRM_MODEL_ID);
        expect(container.querySelector('[role="status"]')).toBeTruthy();
        await broadcast("vrm-model-imported", "b".repeat(64));
        expect(vrm()?.dataset.vrm).toBe(DEFAULT_VRM_MODEL_ID);
        await broadcast("vrm-model-imported", id);
        expect(vrm()?.dataset.vrm).toBe(id);
        expect(container.querySelector('[role="status"]')).toBeNull();
        await broadcast("character-runtime-committed", { revision: 2, runtime: { vrm_model: DEFAULT_VRM_MODEL_ID } });
        expect(vrm()?.dataset.vrm).toBe(DEFAULT_VRM_MODEL_ID);
        await act(async () => vrm()!.click());
        expect(vrm()).toBeNull();
        expect(viewer.modelPath).toBe(BUILTIN_LIVE2D_MODEL_PATH);
        await broadcast("character-runtime-committed", savedModel("custom/face.model3.json", 3));
        expect(vrm()).toBeNull();
        expect(viewer.modelPath).toBe(steam ? BUILTIN_LIVE2D_MODEL_PATH : "custom/face.model3.json");
    } finally {
        policy.mockRestore();
    }
});

it("keeps a saved community model untouched when the Steam pet opens", async () => {
    const policy = vi.spyOn(distributionModule, "distribution", "get").mockReturnValue({
        channel: "steam", allowCustomLive2d: false, allowJailbreak: false, restrictExplicitContent: true,
    });
    const path = "custom/character.model3.json";
    localStorage.setItem(APP_SETTING_KEYS.customModelPath, path);
    try {
        await act(async () => root.render(<PetWindow />));
        expect(viewer.modelPath).toBe(BUILTIN_LIVE2D_MODEL_PATH);
        expect(viewer.modelSource).toBe("builtin");
        expect(vi.mocked(invoke).mock.calls.some(([name]) => name === "get_committed_character_runtime")).toBe(true);
        expect(vi.mocked(listen).mock.calls.some(([name]) => name === "live2d-model-selection-updated")).toBe(false);
        expect(localStorage.getItem(APP_SETTING_KEYS.customModelPath)).toBe(path);
    } finally {
        policy.mockRestore();
        localStorage.removeItem(APP_SETTING_KEYS.customModelPath);
    }
});

// These scenarios explicitly exercise the library and model selection listener
// that only the community build exposes, regardless of Vitest's build mode.
function useCommunityModels() {
    const policy = vi.spyOn(distributionModule, "distribution", "get").mockReturnValue({
        channel: "community", allowCustomLive2d: true, allowJailbreak: true, restrictExplicitContent: false,
    });
    onTestFinished(() => policy.mockRestore());
}

it("honors the saved gaze setting across pet model changes and live updates", async () => {
    useCommunityModels();
    const key = APP_SETTING_KEYS.gazeTracking;
    const id = "c".repeat(64);
    const mock = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation((command, ...rest) => command === "get_committed_character_runtime"
        ? Promise.resolve({ revision: 1, runtime: { vrm_model: id } }) : mock(command, ...rest));
    localStorage.setItem(key, "false");
    onTestFinished(() => localStorage.removeItem(key));
    await act(async () => root.render(<PetWindow />));
    const vrm = () => container.querySelector<HTMLButtonElement>("[data-vrm]");
    expect(vrm()?.dataset.gaze).toBe("false");

    await act(async () => root.render(null));
    vi.mocked(listen).mockClear();
    await act(async () => root.render(<PetWindow />));
    expect(vrm()?.dataset.gaze).toBe("false");

    const change = (value: boolean) => {
        localStorage.setItem(key, String(value));
        act(() => { window.dispatchEvent(new StorageEvent("storage", { key })); });
    };
    change(true);
    expect(vrm()?.dataset.gaze).toBe("true");
    change(false);
    expect(vrm()?.dataset.gaze).toBe("false");

    const event = "character-runtime-committed";
    const listener = vi.mocked(listen).mock.calls.find(([name]) => name === event)![1];
    await act(async () => listener({ event, payload: savedModel("custom/face.model3.json", 2), id: 2 }));
    expect(viewer.gazeTracking).toBe(false);
    localStorage.removeItem(key);
    act(() => { window.dispatchEvent(new StorageEvent("storage", { key: null })); });
    expect(viewer.gazeTracking).toBe(true);
});

it.each(["live2d-model-selection-updated", "character-runtime-committed"] as const)(
    "does not overwrite %s with an older startup model snapshot",
    async name => {
        useCommunityModels();
        const recovered = deferred<ReturnType<typeof savedModel>>();
        const getSnapshot = vi.mocked(invoke).getMockImplementation()!;
        vi.mocked(invoke).mockImplementation((command, ...rest) => command === "get_committed_character_runtime"
            ? recovered.promise : getSnapshot(command, ...rest));
        await act(async () => root.render(<PetWindow />));
        expect(invoke).toHaveBeenCalledWith("get_committed_character_runtime", undefined, undefined);
        const handle = vi.mocked(listen).mock.calls.find(([event]) => event === name)![1];
        const modelPath = "Beta/Beta.model3.json";
        await act(async () => handle({
            event: name, id: 1,
            payload: name === "character-runtime-committed"
                ? savedModel(modelPath, 2)
                : { modelPath, modelUrl: "live2d://localhost/" + modelPath, modelSource: "user" },
        }));
        expect(viewer.modelPath).toBe(modelPath);
        await act(async () => recovered.resolve(savedModel("Alpha/Alpha.model3.json")));
        expect(viewer.modelPath).toBe(modelPath);
    },
);

it("waits for the model listener before taking a fallback snapshot", async () => {
    useCommunityModels();
    const register = deferred<() => void>();
    vi.mocked(listen).mockImplementation((event) => event === "character-runtime-committed"
        ? register.promise : Promise.resolve(() => {}));
    const mock = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation((command, ...rest) => command === "get_committed_character_runtime"
        ? Promise.resolve(savedModel("Saved/Saved.model3.json")) : mock(command, ...rest));
    try {
        await act(async () => root.render(<PetWindow />));
        expect(vi.mocked(invoke).mock.calls.some(([name]) => name === "get_committed_character_runtime")).toBe(false);
        await act(async () => register.resolve(() => {}));
        expect(viewer.modelPath).toBe("Saved/Saved.model3.json");
    } finally {
        register.resolve(() => {});
        vi.mocked(listen).mockResolvedValue(() => {});
    }
});

it.each(["committed", "display"] as const)(
    "only overrides an earlier %s update with a provably newer snapshot",
    async kind => {
        useCommunityModels();
        const register = deferred<() => void>();
        const delayed = kind === "committed" ? "live2d-model-selection-updated" : "character-runtime-committed";
        vi.mocked(listen).mockImplementation((event) => event === delayed
            ? register.promise : Promise.resolve(() => {}));
        const mock = vi.mocked(invoke).getMockImplementation()!;
        let latest = savedModel("Alpha/Alpha.model3.json", 1);
        vi.mocked(invoke).mockImplementation((command, ...rest) => command === "get_committed_character_runtime"
            ? Promise.resolve(latest) : mock(command, ...rest));
        try {
            await act(async () => root.render(<PetWindow />));
            const name = kind === "committed" ? "character-runtime-committed" : "live2d-model-selection-updated";
            const handle = vi.mocked(listen).mock.calls.find(([event]) => event === name)![1];
            const modelPath = "Beta/Beta.model3.json";
            await act(async () => handle({
                event: name, id: 1, payload: kind === "committed" ? savedModel(modelPath, 2)
                    : { modelPath, modelUrl: "live2d://localhost/" + modelPath, modelSource: "user" },
            }));
            expect(viewer.modelPath).toBe(modelPath);
            if (kind === "committed") latest = savedModel("Gamma/Gamma.model3.json", 3);
            await act(async () => register.resolve(() => {}));
            expect(viewer.modelPath).toBe(kind === "committed" ? "Gamma/Gamma.model3.json" : modelPath);
        } finally {
            register.resolve(() => {});
            vi.mocked(listen).mockResolvedValue(() => {});
        }
    },
);

it("keeps the user's model on a role with no model and uses the next explicit selection", async () => {
    useCommunityModels();
    const modelPath = "Custom/Custom.model3.json";
    localStorage.setItem(APP_SETTING_KEYS.customModelPath, modelPath);
    localStorage.setItem(APP_SETTING_KEYS.characterLive2dSource, "user");
    const snapshot = vi.mocked(invoke).getMockImplementation()!;
    const noModel = { revision: 2, runtime: { live2d_model: null } };
    vi.mocked(invoke).mockImplementation((command, ...rest) => command === "get_committed_character_runtime"
        ? Promise.resolve(noModel) : snapshot(command, ...rest));
    try {
        await act(async () => root.render(<PetWindow />));
        expect(viewer.modelPath).toBe(modelPath);
        expect(viewer.modelSource).toBe("user");
        const committed = vi.mocked(listen).mock.calls.find(([name]) => name === "character-runtime-committed")![1];
        const commit = (payload: unknown) => act(async () => committed({ event: "character-runtime-committed", id: 1, payload }));
        await commit({ ...noModel, revision: 3 });
        expect(viewer.modelPath).toBe(modelPath);
        await commit(savedModel("Other/Other.model3.json", 4));
        expect(viewer.modelPath).toBe("Other/Other.model3.json");
    } finally {
        localStorage.removeItem(APP_SETTING_KEYS.customModelPath);
        localStorage.removeItem(APP_SETTING_KEYS.characterLive2dSource);
    }
});

it("does not use a previous package model as a user choice", async () => {
    localStorage.setItem(APP_SETTING_KEYS.customModelPath, "/package/old.model3.json");
    localStorage.setItem(APP_SETTING_KEYS.characterLive2dSource, "package");
    const snapshot = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation((command, ...rest) => command === "get_committed_character_runtime"
        ? Promise.resolve({ revision: 2, runtime: { live2d_model: null } }) : snapshot(command, ...rest));
    try {
        await act(async () => root.render(<PetWindow />));
        expect(viewer.modelSource).toBe("builtin");
    } finally {
        localStorage.removeItem(APP_SETTING_KEYS.customModelPath);
        localStorage.removeItem(APP_SETTING_KEYS.characterLive2dSource);
    }
});

it("keeps the latest logical size when leaving resize mode before the debounce", async () => {
    const resize = await openResize();
    await resize(600, 800);
    await resize(960, 1280);
    expect(saved()).toHaveLength(0);
    await toggleResize();
    await tick();
    expect(config).toMatchObject({ window_width: 480, window_height: 640, render_fps: 30 });
    expect(saved()).toHaveLength(1);
    await act(async () => root.render(null));
    await act(async () => root.render(<PetWindow />));
    expect(viewer.fixedSize).toEqual({ width: 480, height: 640 });
});

it("keeps a first-session manual size across a model change", async () => {
    useCommunityModels();
    const resize = await openResize();
    await act(async () => viewer.onModelLoaded!({ width: 250, height: 400 }));
    await resize(960, 1280);
    await tick();
    expect(config.window_width).toBe(480);
    const change = vi.mocked(listen).mock.calls.find(([name]) => name === "live2d-model-selection-updated")![1];
    await act(async () => change({ event: "live2d-model-selection-updated", id: 1,
        payload: { modelPath: "Beta/Beta.model3.json", modelUrl: "live2d://localhost/Beta/Beta.model3.json", modelSource: "user" } }));
    expect(viewer.modelPath).toBe("Beta/Beta.model3.json");
    await act(async () => viewer.onModelLoaded!({ width: 300, height: 640 }));
    expect(viewer.fixedSize).toEqual({ width: 480, height: 640 });
    expect(config).toMatchObject({ window_width: 480, window_height: 640 });
});

it("ignores a late scale factor from an older resize", async () => {
    const resize = await openResize();
    const first = deferred<number>();
    win.scaleFactor.mockReturnValueOnce(first.promise);
    await resize(600, 800);
    await resize(960, 1280);
    await act(async () => first.resolve(2));
    await tick();
    expect(viewer.fixedSize).toEqual({ width: 480, height: 640 });
    expect(config).toMatchObject({ window_width: 480, window_height: 640 });
});

it("unsubscribes when listener registration finishes after resize mode exits", async () => {
    const registration = deferred<() => void>();
    const stop = vi.fn();
    win.onResized.mockReturnValueOnce(registration.promise);
    const resize = await openResize();
    await toggleResize();
    await act(async () => registration.resolve(stop));
    expect(stop).toHaveBeenCalledOnce();
    await resize(640, 800);
    await tick();
    expect(saved()).toHaveLength(0);
});

it("finishes a resize received before exit even if scale conversion completes later", async () => {
    const resize = await openResize();
    const factor = deferred<number>();
    win.scaleFactor.mockReturnValueOnce(factor.promise);
    await resize(960, 1280);
    await toggleResize();
    await act(async () => factor.resolve(2));
    await tick();
    expect(viewer.fixedSize).toEqual({ width: 480, height: 640 });
    expect(config).toMatchObject({ window_width: 480, window_height: 640 });
    expect(saved()).toHaveLength(1);
});

it("does not persist a late first fit over a manual resize", async () => {
    const resize = await openResize();
    const fit = deferred<null>();
    vi.mocked(invoke).mockImplementationOnce(async name => {
        expect(name).toBe("resize_pet_window");
        return fit.promise;
    });
    await act(async () => { void viewer.onModelLoaded!({ width: 250, height: 400 }); });
    await resize(960, 1280);
    await tick();
    await act(async () => fit.resolve(null));
    expect(config).toMatchObject({ window_width: 480, window_height: 640 });
    expect(saved()).toHaveLength(1);
});

it("preserves a saved size and the scale selected before the debounced write", async () => {
    config.window_width = 450;
    config.window_height = 510;
    const resize = await openResize();
    await act(async () => viewer.onModelLoaded!({ width: 300, height: 640 }));
    expect(viewer.fixedSize).toEqual({ width: 450, height: 510 });
    await resize(960, 1280);
    await act(async () => { document.dispatchEvent(new WheelEvent("wheel", { ctrlKey: true, deltaY: -1 })); });
    await tick();
    expect(config).toMatchObject({ model_scale: 1.02, window_width: 480, window_height: 640 });
});

it("handles a rejected subscription without waiting for resize mode exit", async () => {
    const error = new Error("resize listener unavailable");
    win.onResized.mockRejectedValueOnce(error);
    const log = vi.spyOn(console, "error").mockImplementation(() => {});
    try {
        await openResize();
        expect(log).toHaveBeenCalledWith(error);
        await toggleResize();
        expect(saved()).toHaveLength(0);
    } finally {
        log.mockRestore();
    }
});

function right(type: string, x: number) {
    document.dispatchEvent(new MouseEvent(type, {
        button: type === "mousemove" ? 0 : 2, buttons: type === "mouseup" ? 0 : 2,
        screenX: x, screenY: 100, clientX: x, clientY: 60,
    }));
}

// Release before the next animation frame so setPosition is the final drop.
const dropAt = (x: number) => act(async () => {
    right("mousemove", x);
    right("mouseup", x);
});

it("does not re-enter drag mode when a right click ends before the position read", async () => {
    const position = deferred<{ x: number; y: number }>();
    win.outerPosition.mockReturnValueOnce(position.promise);
    await act(async () => root.render(<PetWindow />));
    await act(async () => right("mousedown", 100));
    await act(async () => right("mouseup", 100));
    expect(container.textContent).toContain("调整窗口大小");
    await act(async () => position.resolve({ x: 10, y: 10 }));
    expect(container.querySelector<HTMLElement>("[data-tauri-drag-region]")!.style.pointerEvents).toBe("none");
    expect(container.textContent).not.toContain("拖动中");
    expect(win.setPosition).not.toHaveBeenCalled();
});

it("uses the new drag origin when an earlier position read completes last", async () => {
    const first = deferred<{ x: number; y: number }>();
    win.outerPosition.mockReturnValueOnce(first.promise).mockResolvedValueOnce({ x: 400, y: 200 });
    await act(async () => root.render(<PetWindow />));
    await act(async () => right("mousedown", 100));
    await act(async () => right("mouseup", 100));
    await act(async () => right("mousedown", 120));
    await act(async () => first.resolve({ x: 10, y: 10 }));
    await dropAt(150);
    expect(config).toMatchObject({ position_x: 430, position_y: 200 });
});

it("does not let the last drop end a newer drag", async () => {
    const drop = deferred<void>();
    win.setPosition.mockReturnValueOnce(drop.promise);
    await act(async () => root.render(<PetWindow />));
    await act(async () => right("mousedown", 100));
    await dropAt(120);
    win.outerPosition.mockResolvedValueOnce({ x: 30, y: 10 });
    await act(async () => right("mousedown", 120));
    await act(async () => drop.resolve());
    expect(container.textContent).toContain("拖动中");
    await dropAt(140);
    expect(config).toMatchObject({ position_x: 50, position_y: 10 });
});

it("finishes a drag released before the position read without opening the menu", async () => {
    const position = deferred<{ x: number; y: number }>();
    win.outerPosition.mockReturnValueOnce(position.promise);
    await act(async () => root.render(<PetWindow />));
    await act(async () => right("mousedown", 100));
    await dropAt(130);
    await act(async () => position.resolve({ x: 10, y: 10 }));
    expect(container.textContent).not.toContain("调整窗口大小");
    expect(container.textContent).not.toContain("拖动中");
    expect(config).toMatchObject({ position_x: 40, position_y: 10 });
});

it("does not save an older drop over a newer one", async () => {
    const drop = deferred<void>();
    win.setPosition.mockReturnValueOnce(drop.promise);
    await act(async () => root.render(<PetWindow />));
    await act(async () => right("mousedown", 100));
    await dropAt(120);
    win.outerPosition.mockResolvedValueOnce({ x: 30, y: 10 });
    await act(async () => right("mousedown", 120));
    await dropAt(140);
    await act(async () => drop.resolve());
    expect(config).toMatchObject({ position_x: 50, position_y: 10 });
});

async function openPetInput() {
    const toggle = vi.mocked(listen).mock.calls.find(([event]) => event === "toggle-chat-input")![1];
    await act(async () => toggle({ event: "toggle-chat-input", id: 1, payload: null }));
    return container.querySelector<HTMLInputElement>('input[placeholder="说点什么..."]')!;
}

const writePetInput = (input: HTMLInputElement, text: string) => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
};

it.each(["Enter", "Escape"] as const)("keeps desktop-pet chat open while composing with %s", async key => {
    sendPetMessage.mockResolvedValue(undefined);
    await act(async () => root.render(<PetWindow />));
    const input = await openPetInput();
    await act(async () => {
        input.dispatchEvent(new CompositionEvent("compositionstart", { bubbles: true }));
        writePetInput(input, "nihao");
    });
    await act(async () => {
        input.dispatchEvent(new KeyboardEvent("keydown", { key, isComposing: true, bubbles: true }));
    });
    expect(sendPetMessage).not.toHaveBeenCalled();
    expect(input.isConnected).toBe(true);
    expect(input.value).toBe("nihao");

    await act(async () => {
        input.dispatchEvent(new CompositionEvent("compositionend", { bubbles: true, data: "你好" }));
        writePetInput(input, "你好");
    });
    await act(async () => {
        input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    });
    expect(sendPetMessage).toHaveBeenCalledExactlyOnceWith("你好");
    expect(input.isConnected).toBe(false);
});

it("still closes desktop-pet chat on ordinary Escape and retains the unsent draft", async () => {
    await act(async () => root.render(<PetWindow />));
    const input = await openPetInput();
    await act(async () => {
        writePetInput(input, "unsent draft");
    });
    await act(async () => {
        input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(sendPetMessage).not.toHaveBeenCalled();
    expect(input.isConnected).toBe(false);
    expect((await openPetInput()).value).toBe("unsent draft");
});

const wheelUp = () => act(async () => {
    document.dispatchEvent(new WheelEvent("wheel", { ctrlKey: true, deltaY: -1 }));
});

it("keeps the last wheel scale when an older config read finishes after resize mode exits", async () => {
    await openResize();
    const first = deferred<PetConfig_Serialize>();
    const snapshot = { ...config };
    vi.mocked(invoke).mockReturnValueOnce(first.promise);
    await wheelUp();
    await wheelUp();
    await toggleResize();
    await act(async () => first.resolve(snapshot));
    expect(config.model_scale).toBeCloseTo(1.04);
});

it("keeps wheel increments while the previous scale write is being echoed", async () => {
    await openResize();
    const first = deferred<void>();
    const original = vi.mocked(invoke).getMockImplementation()!;
    const event = "pet-config-updated";
    const listener = vi.mocked(listen).mock.calls.find(([name]) => name === event)![1];
    let pending = true;
    vi.mocked(invoke).mockImplementation(async (command, ...args) => {
        if (command === "save_pet_config" && pending) {
            pending = false;
            await first.promise;
            await original(command, ...args);
            listener({ event, payload: config, id: 1 });
            return null;
        }
        return original(command, ...args);
    });
    await wheelUp();
    await wheelUp();
    await act(async () => first.resolve());
    await wheelUp();
    expect(config.model_scale).toBeCloseTo(1.06);
});

it("keeps a manual resize and drop when an earlier wheel read finishes late", async () => {
    const resize = await openResize();
    const first = deferred<PetConfig_Serialize>();
    const snapshot = { ...config };
    vi.mocked(invoke).mockReturnValueOnce(first.promise);
    await wheelUp();
    await resize(960, 1280);
    await tick();
    await toggleResize();
    await act(async () => right("mousedown", 100));
    await dropAt(130);
    await act(async () => first.resolve(snapshot));
    expect(config).toMatchObject({
        model_scale: 1.02, window_width: 480, window_height: 640, position_x: 40, position_y: 10,
    });
});

it("keeps live settings while a wheel read is pending and accepts later scale updates", async () => {
    await openResize();
    const first = deferred<PetConfig_Serialize>();
    const snapshot = { ...config };
    vi.mocked(invoke).mockReturnValueOnce(first.promise);
    await wheelUp();
    const event = "pet-config-updated";
    const listener = vi.mocked(listen).mock.calls.find(([name]) => name === event)![1];
    config = { ...config, render_fps: 45, enabled: false };
    await act(async () => listener({ event, payload: config, id: 1 }));
    expect(viewer.maxFps).toBe(45);
    await act(async () => first.resolve(snapshot));
    expect(config).toMatchObject({ model_scale: 1.02, render_fps: 45, enabled: false });
    config = { ...config, model_scale: 1.2 };
    await act(async () => listener({ event, payload: { model_scale: 1.2 }, id: 2 }));
    expect(viewer.scaleMultiplier).toBe(1.2);
    expect(viewer.maxFps).toBe(45);
});

it("ignores a delayed echo between two completed scale writes and the next wheel gesture", async () => {
    await openResize();
    const event = "pet-config-updated";
    const listener = vi.mocked(listen).mock.calls.find(([name]) => name === event)![1];
    await wheelUp();
    const echo = { ...config };
    await wheelUp();
    expect(config.model_scale).toBeCloseTo(1.04);
    await act(async () => listener({ event, payload: echo, id: 1 }));
    await wheelUp();
    expect(config.model_scale).toBeCloseTo(1.06);
});

it("does not roll back a later gesture when a scale confirmation finishes late", async () => {
    await openResize();
    const event = "pet-config-updated";
    const listener = vi.mocked(listen).mock.calls.find(([name]) => name === event)![1];
    const stale = { ...config };
    await wheelUp();
    const confirmation = deferred<PetConfig_Serialize>();
    const snapshot = { ...config };
    vi.mocked(invoke).mockReturnValueOnce(confirmation.promise);
    await act(async () => listener({ event, payload: stale, id: 1 }));
    await wheelUp();
    await act(async () => confirmation.resolve(snapshot));
    expect(viewer.scaleMultiplier).toBeCloseTo(1.04);
    expect(config.model_scale).toBeCloseTo(1.04);
});

it("shows the quota ring on hover and toggles the 本命 lock from the context menu", async () => {
    let policy: { auto_switch_enabled: boolean; locked_character_id: string | null } = {
        auto_switch_enabled: true,
        locked_character_id: null,
    };
    const base = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation((command, args) => {
        if (command === "get_harness_quota") {
            return Promise.resolve([{
                harness: "deepseek-harness", provider: "deepseek", model_name: null,
                kind: "balance", remaining: 42.5, limit: null, unit: "CNY",
                resets_at: null, label: "DeepSeek 余额", updated_at: "2026-12-29T09:00:00.000Z",
            }]);
        }
        if (command === "get_harness_persona_policy") return Promise.resolve({ ...policy });
        if (command === "set_harness_persona_lock") {
            const characterId = (args as { characterId: string | null }).characterId;
            policy = { ...policy, locked_character_id: characterId };
            return Promise.resolve({ ...policy });
        }
        if (command === "get_committed_character_runtime") {
            return Promise.resolve({
                revision: 1,
                runtime: { character_id: "tsumugi", character_name: "Tsumugi", vrm_model: DEFAULT_VRM_MODEL_ID },
            });
        }
        return base(command, args);
    });

    await act(async () => root.render(<PetWindow />));
    await act(async () => { await Promise.resolve(); await Promise.resolve(); });
    const ring = container.querySelector<HTMLElement>("[data-quota-ring]");
    expect(ring).toBeTruthy();
    expect(ring?.style.opacity).toBe("0");
    expect(container.textContent).toContain("余额 ¥42.5");

    const stage = container.querySelector("[data-vrm]")!.parentElement!;
    await act(async () => { stage.dispatchEvent(new MouseEvent("pointerover", { bubbles: true })); });
    expect(ring?.style.opacity).toBe("1");

    const openMenu = async () => {
        for (const type of ["mousedown", "mouseup"]) {
            await act(async () => { document.dispatchEvent(new MouseEvent(type, { button: 2, clientX: 80, clientY: 90 })); });
        }
    };
    const menuButton = (label: string) => Array.from(container.querySelectorAll("button"))
        .find((button) => button.textContent?.includes(label));

    await openMenu();
    const lockButton = menuButton("锁定本命角色（Tsumugi）");
    expect(lockButton).toBeTruthy();
    await act(async () => { lockButton!.click(); });
    expect(vi.mocked(invoke).mock.calls.some(([name, args]) =>
        name === "set_harness_persona_lock"
        && (args as { characterId?: string | null } | undefined)?.characterId === "tsumugi")).toBe(true);

    await openMenu();
    expect(menuButton("解除本命锁定（Tsumugi）")).toBeTruthy();
});

async function renderPowerWindow(onBattery = false) {
    config.render_fps = 60;
    const base = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation((command, args) => {
        if (command === "get_committed_character_runtime") {
            return Promise.resolve({ revision: 1, runtime: { vrm_model: DEFAULT_VRM_MODEL_ID } });
        }
        if (command === "get_pet_power_status") {
            return Promise.resolve({ on_battery: onBattery, fullscreen: false, auto_hidden: false });
        }
        return base(command, args);
    });
    await act(async () => root.render(<PetWindow />));
    await act(async () => { await Promise.resolve(); await Promise.resolve(); });
    const stage = () => container.querySelector<HTMLButtonElement>("[data-vrm]");
    const power = async (payload: unknown) => {
        const listeners = vi.mocked(listen).mock.calls.filter(([name]) => name === "pet-power-status-updated");
        await act(async () => { for (const [, listener] of listeners) listener({ event: "pet-power-status-updated", id: 7, payload }); });
    };
    const applyConfig = async (compute: (current: PetConfig_Serialize) => PetConfig_Serialize) => {
        config = compute(config);
        const listener = vi.mocked(listen).mock.calls.find(([name]) => name === "pet-config-updated")![1];
        await act(async () => listener({ event: "pet-config-updated", id: 8, payload: config }));
    };
    return { stage, power, applyConfig };
}

it("draws the pet again after fullscreen even when settings changed while it was hidden", async () => {
    const { stage, power, applyConfig } = await renderPowerWindow();
    win.isVisible.mockResolvedValue(false);
    await power({ on_battery: false, fullscreen: true, auto_hidden: true });
    await applyConfig(current => ({ ...current }));
    await act(async () => { await vi.advanceTimersByTimeAsync(5100); });
    expect(stage()).toBeNull();

    win.isVisible.mockResolvedValue(true);
    await power({ on_battery: false, fullscreen: false, auto_hidden: false });
    expect(stage()).toBeTruthy();
    expect(stage()?.closest("[hidden]")).toBeNull();
});

it("applies battery caps, fullscreen pause and fullscreen throttle to the live pet stage", async () => {
    const { stage, power, applyConfig } = await renderPowerWindow();
    expect(stage()?.dataset.maxFps).toBe("60");
    expect(stage()?.dataset.idle).toBe("false");

    await power({ on_battery: true, fullscreen: false, auto_hidden: false });
    expect(stage()?.dataset.maxFps).toBe("30");
    await act(async () => { await vi.advanceTimersByTimeAsync(10_000); });
    expect(stage()?.dataset.maxFps).toBe("15");
    expect(stage()?.dataset.idle).toBe("true");

    await power({ on_battery: true, fullscreen: true, auto_hidden: true });
    expect(stage()).toBeNull();
    expect(container.querySelector("[data-pet-power-paused='true']")).toBeTruthy();
    expect(container.querySelector("[data-pet-power-mode='paused']")).toBeTruthy();

    await applyConfig(current => ({ ...current, fullscreen_behavior: "throttle-only" }));
    expect(container.querySelector("[data-pet-power-paused='false']")).toBeTruthy();
    expect(stage()?.dataset.maxFps).toBe("5");

    await applyConfig(current => ({ ...current, fullscreen_behavior: "ignore" }));
    expect(stage()?.dataset.maxFps).toBe("15");
});

it("uses startup battery status and lets the battery saver switch disable the battery cap", async () => {
    const { stage, applyConfig } = await renderPowerWindow(true);
    expect(stage()?.dataset.maxFps).toBe("30");
    await applyConfig(current => ({ ...current, battery_saver_enabled: false }));
    expect(stage()?.dataset.maxFps).toBe("60");
});

it("returns to full render FPS when idle frame limiting is disabled", async () => {
    const { stage, applyConfig } = await renderPowerWindow();
    await act(async () => { await vi.advanceTimersByTimeAsync(10_000); });
    expect(stage()?.dataset.maxFps).toBe("18");
    await applyConfig(current => ({ ...current, idle_throttle_enabled: false }));
    expect(stage()?.dataset.maxFps).toBe("60");
});
