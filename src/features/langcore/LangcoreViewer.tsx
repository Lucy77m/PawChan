// pattern: Imperative Shell
import { convertFileSrc } from "@tauri-apps/api/core";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { interactionService } from "@/core/services/interaction-service";
import { commands } from "@/lib/generated/ipc";
import type { AvatarDisplayMode, AvatarViewProps } from "../avatar/AvatarStage";
import { useAvatarPerformance } from "../avatar/useAvatarPerformance";
import { LangcorePerformer } from "./LangcorePerformer";
import { LangcoreRenderer, type ViewBox } from "./renderer";
import { parseRig, type LangcoreRig } from "./rig";

/** Logical height reported to the pet window on first fit. */
const PET_HEIGHT = 520;
/** Some WebViews never report a restored context, so rebuild after this delay anyway. */
const RESTORE_TIMEOUT_MS = 1500;
/** Waits between rebuilds while a replacement GPU process is still starting. */
const REBUILD_DELAYS_MS = [1000, 3000, 8000];

export function langcorePartUrl(modelId: string, file: string): string {
    if (!/^[a-f0-9]{64}$/.test(modelId)) throw new Error("Invalid LangCore model ID");
    return convertFileSrc(`${modelId}/${file}`, "langcore");
}

export function viewBox(rig: LangcoreRig, mode: AvatarDisplayMode): ViewBox {
    const { x, y, w, h } = rig.content;
    const share = mode === "upper" ? 0.55 : mode === "upper-thigh" ? 0.75 : 1;
    // Leave room for head turns and swaying hair.
    const pad = w * 0.05;
    return { x: x - pad, y: y - pad, w: w + pad * 2, h: h * share + pad };
}

async function loadImages(modelId: string, rig: LangcoreRig, signal: AbortSignal) {
    const files = [...new Set(rig.parts.map((part) => part.file))];
    const images = new Map<string, ImageBitmap>();
    await Promise.all(files.map(async (file) => {
        const response = await fetch(langcorePartUrl(modelId, file), { signal });
        if (!response.ok) throw new Error(`LangCore layer ${file} is unavailable`);
        images.set(file, await createImageBitmap(await response.blob()));
    }));
    return images;
}

interface LangcoreViewerProps extends AvatarViewProps {
    modelId: string;
    onLoadError: (error: unknown) => void;
}

export default function LangcoreViewer(props: LangcoreViewerProps) {
    const { modelId, className } = props;
    const containerRef = useRef<HTMLDivElement>(null);
    const performer = useRef<LangcorePerformer | null>(null);
    const view = useRef(props);
    const [revision, setRevision] = useState(0);
    /** Failed rebuilds since the context was lost; null while the context is healthy. */
    const failedRebuilds = useRef<number | null>(null);
    const current = useCallback(() => performer.current, []);
    useAvatarPerformance(current);
    useLayoutEffect(() => { view.current = props; });

    useEffect(() => {
        const container = containerRef.current!;
        const controller = new AbortController();
        const { signal } = controller;
        let renderer: LangcoreRenderer | null = null;
        let frame = 0;
        let lost = false;
        let rebuildTimer: number | undefined;
        const canvas = document.createElement("canvas");
        canvas.style.cssText = "display: block; width: 100%; height: 100%";
        const fail = (error: unknown) => {
            if (signal.aborted) return;
            const delay = failedRebuilds.current === null ? undefined : REBUILD_DELAYS_MS[failedRebuilds.current++];
            if (delay === undefined) view.current.onLoadError(error);
            else rebuildTimer = window.setTimeout(rebuild, delay);
        };
        const rebuild = () => {
            if (!signal.aborted) setRevision((value) => value + 1);
        };
        canvas.addEventListener("webglcontextlost", (event) => {
            // Without this the browser never restores the context.
            event.preventDefault();
            if (lost) return;
            lost = true;
            failedRebuilds.current = 0;
            cancelAnimationFrame(frame);
            rebuildTimer = window.setTimeout(rebuild, RESTORE_TIMEOUT_MS);
        }, { signal });
        // Layer textures died with the old context, so start over on a fresh canvas.
        canvas.addEventListener("webglcontextrestored", rebuild, { signal });

        const start = async () => {
            const { rig_json } = await commands.getLangcoreRig(modelId);
            const rig = parseRig(rig_json);
            const images = await loadImages(modelId, rig, signal);
            if (signal.aborted) return;
            container.appendChild(canvas);
            renderer = new LangcoreRenderer(canvas, rig, images);
            failedRebuilds.current = null;
            for (const image of images.values()) image.close();
            const actor = new LangcorePerformer();
            performer.current = actor;

            let pointer: { x: number; y: number; at: number } | null = null;
            window.addEventListener("pointermove", (event) => {
                const rect = container.getBoundingClientRect();
                if (!rect.width || !rect.height) return;
                pointer = {
                    x: Math.max(-1, Math.min(1, (event.clientX - rect.left - rect.width / 2) / (rect.width / 2))),
                    y: Math.max(-1, Math.min(1, (event.clientY - rect.top - rect.height * 0.3) / (rect.height / 2))),
                    at: performance.now(),
                };
            }, { signal });
            window.addEventListener("blur", () => { pointer = null; }, { signal });
            container.addEventListener("pointerup", (event) => {
                if (event.button !== 0) return;
                const rect = container.getBoundingClientRect();
                const share = rect.height ? (event.clientY - rect.top) / rect.height : 0.5;
                const hitArea = share < 0.4 ? "head" : share > 0.75 ? "leg" : "body";
                actor.tap();
                view.current.onHitAreaTap?.(hitArea);
                void interactionService.handleGesture({ hitArea, gesture: "tap", consecutiveTaps: 1 }, actor);
            }, { signal });

            const box = () => viewBox(rig, view.current.fixedSize ? "full" : view.current.displayMode ?? "full");
            const first = box();
            view.current.onModelLoaded?.({ width: Math.round((PET_HEIGHT * first.w) / first.h), height: PET_HEIGHT });

            let last: number | null = null;
            let next = 0;
            const render = (now: number) => {
                if (signal.aborted || lost || !renderer) return;
                const limit = view.current.maxFps ?? 0;
                if (limit <= 0 || now + 0.5 >= next) {
                    const { fixedSize, idle, scaleMultiplier, gazeTracking } = view.current;
                    const width = fixedSize?.width ?? container.clientWidth;
                    const height = fixedSize?.height ?? container.clientHeight;
                    if (width > 0 && height > 0) {
                        const ratio = Math.min(window.devicePixelRatio || 1, idle ? 1 : 2);
                        const bufferWidth = Math.floor(width * ratio);
                        const bufferHeight = Math.floor(height * ratio);
                        if (canvas.width !== bufferWidth || canvas.height !== bufferHeight) {
                            canvas.width = bufferWidth;
                            canvas.height = bufferHeight;
                        }
                        const gaze = gazeTracking !== false && pointer && now - pointer.at < 3600 ? pointer : null;
                        const delta = last === null ? 0 : (now - last) / 1000;
                        try {
                            renderer.render(actor.update(delta, gaze), box(), scaleMultiplier ?? 1);
                        } catch (error) {
                            fail(error);
                            return;
                        }
                        last = now;
                        next = limit > 0 ? Math.max(next + 1000 / limit, now) : now;
                    }
                }
                frame = requestAnimationFrame(render);
            };
            const syncVisibility = () => {
                cancelAnimationFrame(frame);
                last = null;
                next = 0;
                if (!document.hidden) frame = requestAnimationFrame(render);
            };
            document.addEventListener("visibilitychange", syncVisibility, { signal });
            syncVisibility();
        };
        void start().catch(fail);

        return () => {
            controller.abort();
            cancelAnimationFrame(frame);
            window.clearTimeout(rebuildTimer);
            performer.current = null;
            renderer?.dispose();
            canvas.remove();
        };
    }, [modelId, revision]);

    return <div ref={containerRef} className={className} style={{ width: "100%", height: "100%", overflow: "hidden" }} />;
}
