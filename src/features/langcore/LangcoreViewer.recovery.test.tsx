// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import LangcoreViewer from "./LangcoreViewer";

const createRenderer = vi.hoisted(() => vi.fn());
vi.mock("./renderer", () => ({
    LangcoreRenderer: class {
        constructor() { createRenderer(); }
        render = vi.fn();
        dispose = vi.fn();
    },
}));
vi.mock("./rig", () => ({ parseRig: () => ({ parts: [], content: { x: 0, y: 0, w: 100, h: 200 } }) }));
vi.mock("@/lib/generated/ipc", () => ({ commands: { getLangcoreRig: vi.fn(async () => ({ rig_json: "{}" })) } }));
vi.mock("@/core/services/interaction-service", () => ({ interactionService: { handleGesture: vi.fn() } }));
vi.mock("../avatar/useAvatarPerformance", () => ({ useAvatarPerformance: vi.fn() }));

let host: HTMLDivElement;
let root: Root;
const onLoadError = vi.fn();
const canvas = () => host.querySelector("canvas");
const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });

beforeEach(async () => {
    vi.useFakeTimers();
    vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
    vi.clearAllMocks();
    host = document.createElement("div");
    root = createRoot(host);
    await act(async () => root.render(<LangcoreViewer modelId={"a".repeat(64)} onLoadError={onLoadError} />));
    await wait(0);
});

afterEach(() => {
    act(() => root.unmount());
    vi.unstubAllGlobals();
    vi.useRealTimers();
});

function loseContext() {
    const event = new Event("webglcontextlost", { cancelable: true });
    canvas()!.dispatchEvent(event);
    return event;
}

it("rebuilds on a fresh canvas once the graphics context is restored", async () => {
    const before = canvas()!;
    expect(loseContext().defaultPrevented).toBe(true);
    await act(async () => { before.dispatchEvent(new Event("webglcontextrestored")); });
    await wait(0);
    expect(canvas()).toBeTruthy();
    expect(canvas()).not.toBe(before);
    await wait(5000);
    expect(createRenderer).toHaveBeenCalledTimes(2);
    expect(onLoadError).not.toHaveBeenCalled();
});

it("rebuilds without a restore event and waits for the GPU to come back", async () => {
    const before = canvas()!;
    createRenderer.mockImplementationOnce(() => { throw new Error("WebGL2 is unavailable"); });
    loseContext();
    await wait(1500);
    expect(createRenderer).toHaveBeenCalledTimes(2);
    expect(onLoadError).not.toHaveBeenCalled();
    await wait(1000);
    expect(createRenderer).toHaveBeenCalledTimes(3);
    expect(canvas()).not.toBe(before);
    expect(onLoadError).not.toHaveBeenCalled();
});

it("reports the failure when the graphics context never comes back", async () => {
    createRenderer.mockImplementation(() => { throw new Error("WebGL2 is unavailable"); });
    loseContext();
    for (const delay of [1500, 1000, 3000]) await wait(delay);
    expect(onLoadError).not.toHaveBeenCalled();
    await wait(8000);
    expect(onLoadError).toHaveBeenCalledOnce();
    createRenderer.mockReset();
});
