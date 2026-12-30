import { commands, events } from "@/lib/generated/ipc";
import type { HarnessPersonaPolicy_Serialize } from "@/lib/generated/ipc";
import { useSpeechPlayback } from "@/ui/hooks/useIdleFrameLimit";
import { ttsService } from "../core/services";
// pattern: Imperative Shell

import { useState, useEffect, useRef, useCallback, useMemo, useSyncExternalStore } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { getCurrentWindow, PhysicalPosition } from "@tauri-apps/api/window";
import { AvatarStage, type AvatarModel } from "../features/avatar/AvatarStage";
import PetContextMenu from "../features/pet/PetContextMenu";
import { usePetChat } from "../features/pet/usePetChat";
import { live2dUrl } from "../lib/utils";
import { getCommittedCharacterRuntime } from "../lib/kokoro-bridge";
import { distribution } from "../lib/distribution";
import { APP_SETTING_KEYS, readBooleanSetting, readStringSetting } from "../lib/app-settings";
import { resolveFrontendAssetSource } from "../features/characters/character-runtime-profile";
import { BUILTIN_LIVE2D_MODEL_PATH, mapLive2dModelUrl } from "../features/live2d/live2d-model-url";
import { selectPetModelSelection } from "./pet-runtime-selection";
import "../features/pet/pet-surface.css";
import { useCompanionMood } from "../features/pet/useCompanionMood";
import { useTranslation } from "react-i18next";
import { ArrowUp } from "lucide-react";
import { useHarnessState } from "../features/harness/useHarnessState";
import { useLangcoreBinding } from "../features/langcore/useLangcoreBinding";
import PetFeeding from "../features/workshop/PetFeeding";
import PetMoment from "../features/workshop/PetMoment";
import WeatherLayer from "../features/workshop/WeatherLayer";
import { useHarnessQuota } from "../features/harness/useHarnessQuota";
import { isHarnessActiveState } from "../features/harness/harness-state";
import { isQuotaLow } from "../features/harness/quota";
import HarnessStatusPill from "../features/harness/HarnessStatusPill";
import HarnessQuotaRing from "../features/harness/HarnessQuotaRing";
import {
    DEFAULT_PET_POWER_SETTINGS,
    PET_IDLE_DELAY_MS,
    mergePetPowerSettings,
    readPetPowerSettings,
    readPetPowerStatus,
    resolvePetPowerFrame,
    type PetPowerSettings,
    type PetPowerStatus,
} from "../features/pet/pet-power";

type ResizeDirection = "East" | "North" | "NorthEast" | "NorthWest" | "South" | "SouthEast" | "SouthWest" | "West";

function subscribeGazeTracking(onChange: () => void) {
    const onStorage = (event: StorageEvent) => {
        if (event.key === APP_SETTING_KEYS.gazeTracking || event.key === null) onChange();
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
}

export default function PetWindow() {
    useEffect(() => { void ttsService.init(); return () => ttsService.cleanup(); }, []);
    // Get window reference once at module load, not on every render
    const currentWindowRef = useRef(getCurrentWindow());
    const currentWindow = currentWindowRef.current;

    const [model, setModelSelection] = useState<AvatarModel>();
    const [selectionReady, setSelectionReady] = useState(false);
    const [activeCharacter, setActiveCharacter] = useState<{ id: string; name: string } | null>(null);
    const [personaPolicy, setPersonaPolicy] = useState<HarnessPersonaPolicy_Serialize | null>(null);
    const gazeTracking = useSyncExternalStore(
        subscribeGazeTracking,
        () => readBooleanSetting(APP_SETTING_KEYS.gazeTracking, true),
    );

    // Subscribe before recovering the initial snapshot so we cannot miss a
    // model change while this auxiliary window is starting.
    useEffect(() => {
        let disposed = false;
        let modelUpdateRevision = 0;
        let lastCommittedRevision: number | null = null;
        const applyCommittedSelection = (committed: Awaited<ReturnType<typeof getCommittedCharacterRuntime>>) => {
            if (committed?.runtime.character_id) {
                setActiveCharacter({
                    id: committed.runtime.character_id,
                    name: committed.runtime.character_name || committed.runtime.character_id,
                });
            }
            const vrmModel = committed?.runtime.vrm_model;
            if (vrmModel) {
                setModelSelection({ kind: "vrm", id: vrmModel });
                return;
            }
            if (!distribution.allowCustomLive2d) {
                setModelSelection(undefined);
                return;
            }
            // Match the main stage's fallback: user model choices survive a
            // character without a model, unlike the previous package's assets.
            const modelPath = readStringSetting(APP_SETTING_KEYS.customModelPath, "") || null;
            const marker = readStringSetting(APP_SETTING_KEYS.characterLive2dSource, "");
            const userModel = resolveFrontendAssetSource(marker, modelPath) === "user" ? modelPath : null;
            const next = selectPetModelSelection(committed, BUILTIN_LIVE2D_MODEL_PATH, userModel);
            setModelSelection({
                kind: "live2d",
                path: next.modelPath,
                url: mapLive2dModelUrl(next.modelPath, next.source, convertFileSrc, live2dUrl),
                source: next.source,
            });
        };
        const registrations = [
            ...(distribution.allowCustomLive2d ? [events.live2dModelSelectionUpdated.listen((event) => {
                if (disposed) return;
                modelUpdateRevision++;
                setSelectionReady(true);
                lastCommittedRevision = null; // Display selections can precede their commit.
                setModelSelection({
                    kind: "live2d",
                    path: event.payload.modelPath,
                    url: event.payload.modelUrl,
                    source: event.payload.modelSource ?? (event.payload.customModelPath ? "user" : "builtin"),
                });
            })] : []),
            events.characterRuntimeCommitted.listen((event) => {
                if (disposed) return;
                modelUpdateRevision++;
                setSelectionReady(true);
                lastCommittedRevision = event.payload.revision;
                applyCommittedSelection(event.payload);
            }),
        ].map(registration => registration.catch(error => {
            if (!disposed) console.warn("[PetWindow] failed to subscribe to model updates", error);
        }));

        void Promise.all(registrations).then(async () => {
            if (disposed) return;
            const startedAt = modelUpdateRevision;
            const committed = await getCommittedCharacterRuntime();
            if (disposed || startedAt !== modelUpdateRevision) return;
            // Do not overrule an unversioned display selection, or a committed
            // event that is at least as new as this snapshot.
            if (startedAt === 0 || (lastCommittedRevision !== null && committed && committed.revision > lastCommittedRevision)) {
                applyCommittedSelection(committed);
            }
        }).catch(error => {
            if (!disposed) console.warn("[PetWindow] failed to recover committed character runtime", error);
        }).finally(() => {
            if (!disposed) setSelectionReady(true);
        });

        return () => {
            disposed = true;
            for (const registration of registrations) {
                void registration.then(stop => stop?.()).catch(console.error);
            }
        };
    }, []);
    const [isDragMode, setIsDragMode] = useState(false);
    const [isResizeMode, setIsResizeMode] = useState(false);
    const [contextMenu, setContextMenu] = useState<{ visible: boolean; x: number; y: number }>({
        visible: false, x: 0, y: 0,
    });
    const [chatInputVisible, setChatInputVisible] = useState(false);
    const [chatInput, setChatInput] = useState("");
    const [canvasSize, setCanvasSize] = useState<{ width: number; height: number } | null>(null);
    const inputRef = useRef<HTMLInputElement>(null);
    const isDragModeRef = useRef(false);
    const isResizeModeRef = useRef(false);
    const rightClickStartRef = useRef<{ x: number; y: number } | null>(null);
    const userScaleMultiplierRef = useRef(1);
    // Zero means this window still needs its first fit. Native resize events
    // claim their revision before the asynchronous physical-to-logical conversion.
    const sizeRevision = useRef(0);
    const geometryWrite = useRef(Promise.resolve());
    const pendingScale = useRef<{ model_scale: number } | null>(null);
    const configRevision = useRef(0);
    const scaleRevision = useRef(0);
    const [configLoaded, setConfigLoaded] = useState(false);
    const [scaleMultiplier, setScaleMultiplier] = useState(1);
    const [renderFps, setRenderFps] = useState(60);
    const [powerSettings, setPowerSettings] = useState<PetPowerSettings>({ ...DEFAULT_PET_POWER_SETTINGS });
    const [powerStatus, setPowerStatus] = useState<PetPowerStatus>(() => readPetPowerStatus(null));
    const [idleReached, setIdleReached] = useState(false);
    const { isStreaming, sendMessage } = usePetChat();
    const harnessState = useHarnessState();
    const mood = useCompanionMood();
    const { t } = useTranslation();
    const harnessQuotas = useHarnessQuota();
    const harnessQuotaLow = harnessQuotas.some(isQuotaLow);
    const langcoreId = useLangcoreBinding(activeCharacter?.id);
    const stageModel = useMemo<AvatarModel | undefined>(
        () => langcoreId ? { kind: "langcore", id: langcoreId } : model,
        [langcoreId, model],
    );

    useEffect(() => {
        let disposed = false;
        void commands.getPetPowerStatus().then((status) => {
            if (!disposed) setPowerStatus(readPetPowerStatus(status));
        }).catch((error) => {
            console.warn("[PetWindow] Failed to read pet power status", error);
        });
        const unlisten = events.petPowerStatusUpdated.listen(({ payload }) => {
            if (!disposed) setPowerStatus(readPetPowerStatus(payload));
        });
        return () => {
            disposed = true;
            void unlisten.then((stop) => stop()).catch(() => {});
        };
    }, []);

    useEffect(() => {
        let disposed = false;
        void commands.getHarnessPersonaPolicy().then((policy) => {
            if (!disposed && policy) setPersonaPolicy(policy);
        }).catch(() => {});
        const unlisten = events.harnessPersonaUpdated.listen(({ payload }) => {
            if (!disposed && payload) setPersonaPolicy(payload);
        });
        return () => {
            disposed = true;
            void unlisten.then((stop) => stop()).catch(() => {});
        };
    }, []);

    const speaking = useSpeechPlayback();
    const [stageState, setStageState] = useState<"visible" | "hidden" | "released">("visible");
    const [hovered, setHovered] = useState(false);
    const harnessActive = harnessState ? isHarnessActiveState(harnessState.state) : false;
    const active = speaking || hovered || isStreaming || isDragMode || isResizeMode || chatInputVisible || contextMenu.visible || harnessActive;

    useEffect(() => {
        if (active) {
            setIdleReached(false);
            return;
        }
        const timer = window.setTimeout(() => setIdleReached(true), PET_IDLE_DELAY_MS);
        return () => window.clearTimeout(timer);
    }, [active]);

    const powerFrame = resolvePetPowerFrame({
        renderFps,
        settings: powerSettings,
        onBattery: powerStatus.onBattery,
        fullscreen: powerStatus.fullscreen,
        active,
        idle: idleReached,
    });
    const frameLimit = powerFrame.fps;

    // On mount: restore saved window size from config
    useEffect(() => {
        let disposed = false;
        commands.getPetConfig().then(cfg => {
            if (disposed) return;
            if (sizeRevision.current === 0 && typeof cfg.window_width === "number" && cfg.window_width >= 100
                && typeof cfg.window_height === "number" && cfg.window_height >= 100) {
                sizeRevision.current++;
                setCanvasSize({ width: cfg.window_width, height: cfg.window_height });
                commands.resizePetWindow(cfg.window_width, cfg.window_height).catch(console.error);
            }
            const savedMultiplier = cfg.model_scale && cfg.model_scale > 0 ? cfg.model_scale : 1;
            userScaleMultiplierRef.current = savedMultiplier;
            setScaleMultiplier(savedMultiplier);
            setRenderFps(typeof cfg.render_fps === "number" ? cfg.render_fps : 60);
            setPowerSettings(readPetPowerSettings(cfg));
            setConfigLoaded(true);
        }).catch(() => {
            if (!disposed) setConfigLoaded(true); // 即使失败也要允许渲染
        });
        return () => { disposed = true; };
    }, []);

    useEffect(() => {
        // A hidden native WebView can still report document.hidden === false.
        // Keep the window and chat draft, but release the renderer after a short toggle.
        let visibilityRevision = 0;
        let disposed = false;
        let releaseTimer: number | undefined;
        const syncVisibility = () => {
            if (disposed) return;
            const revision = ++visibilityRevision;
            void currentWindow.isVisible().then(visible => {
                if (disposed || revision !== visibilityRevision) return;
                if (visible) {
                    window.clearTimeout(releaseTimer);
                    releaseTimer = undefined;
                    setStageState("visible");
                } else if (releaseTimer === undefined) {
                    setHovered(false);
                    setStageState("hidden");
                    releaseTimer = window.setTimeout(() => setStageState("released"), 5000);
                }
            }).catch(console.error);
        };
        window.addEventListener("focus", syncVisibility);
        // Leaving fullscreen shows the window again without focusing it.
        const unlistenPower = events.petPowerStatusUpdated.listen(syncVisibility);
        const unlisten = events.petConfigUpdated.listen((event) => {
            syncVisibility();
            const cfg = event.payload;

            configRevision.current++;
            if (!pendingScale.current && typeof cfg.model_scale === "number" && cfg.model_scale > 0) {
                const revision = ++scaleRevision.current;
                // Native saves precede broadcasts, but JS may receive a previous
                // f32 scale after a later save has already resolved.
                if (Math.fround(cfg.model_scale) !== Math.fround(userScaleMultiplierRef.current)) {
                    void commands.getPetConfig().then(({ model_scale }) => {
                        if (revision !== scaleRevision.current || !model_scale || model_scale <= 0) return;
                        userScaleMultiplierRef.current = model_scale;
                        setScaleMultiplier(model_scale);
                    }).catch(console.error);
                }
            }

            if (typeof cfg.render_fps === "number") {
                setRenderFps(cfg.render_fps);
            }
            setPowerSettings(previous => mergePetPowerSettings(previous, cfg));
        });

        void unlisten.then(syncVisibility).catch(console.error);
        return () => {
            disposed = true;
            window.clearTimeout(releaseTimer);
            window.removeEventListener("focus", syncVisibility);
            scaleRevision.current++;
            unlisten.then(fn => fn()).catch(console.error);
            unlistenPower.then(fn => fn()).catch(console.error);
        };
    }, [currentWindow]);

    // savePetConfig replaces the whole snapshot. Serialize read + write, not just
    // the write, and discard reads overtaken by a newer gesture or settings event.
    const saveGeometry = useCallback((
        patch: { model_scale: number } | { window_width: number; window_height: number } | { position_x: number; position_y: number },
        current: () => boolean,
    ) => {
        geometryWrite.current = geometryWrite.current.then(async () => {
            while (current()) {
                const revision = configRevision.current;
                const cfg = await commands.getPetConfig();
                if (!current()) return;
                if (revision !== configRevision.current) continue;
                await commands.savePetConfig({ ...cfg, ...patch });
                return;
            }
        }).catch(error => console.error("[PetWindow] Failed to save geometry:", error));
        return geometryWrite.current;
    }, []);

    const saveSize = useCallback((revision: number, width: number, height: number) =>
        saveGeometry({ window_width: width, window_height: height }, () => revision === sizeRevision.current),
    [saveGeometry]);

    const handleModelLoaded = useCallback(async (bounds: { width: number; height: number }) => {
        if (sizeRevision.current !== 0) return;
        const revision = ++sizeRevision.current;
        const width = Math.ceil(bounds.width + 30);
        const height = Math.ceil(bounds.height + 30);
        setCanvasSize({ width, height });
        try {
            await commands.resizePetWindow(width, height);
            void saveSize(revision, width, height);
        } catch (error) {
            if (revision === sizeRevision.current) sizeRevision.current = 0;
            console.error("[PetWindow] Failed to resize window:", error);
        }
    }, [saveSize]);

    // Keep ref in sync for use in native event listeners
    useEffect(() => {
        isDragModeRef.current = isDragMode;
        isResizeModeRef.current = isResizeMode;
    }, [isDragMode, isResizeMode]);

    // Resize mode: drag edges to resize window + Ctrl+Wheel to fine-tune model scale
    useEffect(() => {
        if (!isResizeMode) return;
        currentWindow.setResizable(true).catch(console.error);

        const EDGE_SIZE = 10; // px from edge to detect resize

        const detectEdge = (e: MouseEvent): 'n' | 's' | 'e' | 'w' | 'ne' | 'nw' | 'se' | 'sw' | null => {
            const rect = document.body.getBoundingClientRect();
            const x = e.clientX;
            const y = e.clientY;

            const nearTop = y < EDGE_SIZE;
            const nearBottom = y > rect.height - EDGE_SIZE;
            const nearLeft = x < EDGE_SIZE;
            const nearRight = x > rect.width - EDGE_SIZE;

            if (nearTop && nearLeft) return 'nw';
            if (nearTop && nearRight) return 'ne';
            if (nearBottom && nearLeft) return 'sw';
            if (nearBottom && nearRight) return 'se';
            if (nearTop) return 'n';
            if (nearBottom) return 's';
            if (nearLeft) return 'w';
            if (nearRight) return 'e';
            return null;
        };

        const getCursor = (edge: ReturnType<typeof detectEdge>): string => {
            if (!edge) return 'default';
            const cursors = {
                n: 'ns-resize',
                s: 'ns-resize',
                e: 'ew-resize',
                w: 'ew-resize',
                ne: 'nesw-resize',
                nw: 'nwse-resize',
                se: 'nwse-resize',
                sw: 'nesw-resize',
            };
            return cursors[edge];
        };

        const getResizeDirection = (edge: NonNullable<ReturnType<typeof detectEdge>>): ResizeDirection => {
            const directions: Record<NonNullable<ReturnType<typeof detectEdge>>, ResizeDirection> = {
                n: "North", s: "South", e: "East", w: "West",
                ne: "NorthEast", nw: "NorthWest", se: "SouthEast", sw: "SouthWest",
            };
            return directions[edge];
        };

        const handleMouseMove = (e: MouseEvent) => {
            const edge = detectEdge(e);
            document.body.style.cursor = getCursor(edge);
        };

        const handleMouseDown = async (e: MouseEvent) => {
            const edge = detectEdge(e);
            if (edge) {
                e.preventDefault();
                try {
                    await currentWindow.startResizeDragging(getResizeDirection(edge));
                } catch (err) {
                    console.error("[PetWindow] startResizeDragging failed:", err);
                }
            }
        };

        const handleMouseUp = () => {
            document.body.style.cursor = 'default';
        };

        const handleWheel = (e: WheelEvent) => {
            if (e.ctrlKey) {
                e.preventDefault();

                const delta = e.deltaY > 0 ? -0.02 : 0.02;
                const nextMultiplier = Math.max(0.5, Math.min(2.5, userScaleMultiplierRef.current + delta));
                scaleRevision.current++;
                userScaleMultiplierRef.current = nextMultiplier;
                setScaleMultiplier(nextMultiplier);

                const patch = { model_scale: nextMultiplier };
                pendingScale.current = patch;
                void saveGeometry(patch, () => pendingScale.current === patch).then(() => {
                    if (pendingScale.current === patch) pendingScale.current = null;
                });
            }
        };

        document.addEventListener('mousemove', handleMouseMove);
        document.addEventListener('mousedown', handleMouseDown);
        document.addEventListener('mouseup', handleMouseUp);
        document.addEventListener('wheel', handleWheel, { passive: false });

        return () => {
            currentWindow.setResizable(false).catch(console.error);
            document.removeEventListener('mousemove', handleMouseMove);
            document.removeEventListener('mousedown', handleMouseDown);
            document.removeEventListener('mouseup', handleMouseUp);
            document.removeEventListener('wheel', handleWheel);
            document.body.style.cursor = 'default';
        };
    }, [currentWindow, isResizeMode, saveGeometry]);

    // Save window size after native resize completes
    useEffect(() => {
        if (!isResizeMode) return;

        let closed = false;
        let saveTimer: ReturnType<typeof setTimeout> | undefined;
        let pendingSave: (() => void) | undefined;
        const flush = () => {
            clearTimeout(saveTimer);
            pendingSave?.();
            pendingSave = undefined;
        };

        let unlisten: (() => void) | undefined;
        currentWindow.onResized(({ payload: size }) => {
            if (closed) return;
            const revision = ++sizeRevision.current;
            void currentWindow.scaleFactor().then(factor => {
                if (revision !== sizeRevision.current) return;
                const logicalSize = size.toLogical(factor);
                const width = Math.round(logicalSize.width);
                const height = Math.round(logicalSize.height);
                setCanvasSize({ width, height });
                pendingSave = () => { void saveSize(revision, width, height); };
                clearTimeout(saveTimer);
                // The last native event may finish converting after mode exit.
                if (closed) flush();
                else saveTimer = setTimeout(flush, 150);
            }).catch(error => {
                console.error("[PetWindow] Failed to convert resized window size to logical pixels:", error);
            });
        }).then(stop => {
            if (closed) stop();
            else unlisten = stop;
        }).catch(console.error);

        return () => {
            closed = true;
            flush();
            unlisten?.();
        };
    }, [currentWindow, isResizeMode, saveSize]);

    // Right-click: short click for menu, drag for window move
    useEffect(() => {
        let dragStartPos: { x: number; y: number; position: Promise<PhysicalPosition | null> } | null = null;
        let windowStartPos: PhysicalPosition | null = null;
        let latestDrop = 0;
        let hasMoved = false;
        let pendingWindowPos: { x: number; y: number } | null = null;
        let moveRafId: number | null = null;
        let moveInFlight = false;

        const flushWindowMove = async () => {
            moveRafId = null;
            if (!pendingWindowPos || moveInFlight) return;

            const nextPos = pendingWindowPos;
            pendingWindowPos = null;
            moveInFlight = true;

            try {
                await currentWindow.setPosition(new PhysicalPosition(nextPos.x, nextPos.y));
            } catch (e) {
                console.error("[PetWindow] Failed to set position:", e);
            } finally {
                moveInFlight = false;
                if (pendingWindowPos && isDragModeRef.current && moveRafId === null) {
                    moveRafId = requestAnimationFrame(() => {
                        void flushWindowMove();
                    });
                }
            }
        };

        const scheduleWindowMove = (x: number, y: number) => {
            pendingWindowPos = { x, y };
            if (moveRafId !== null || moveInFlight) return;

            moveRafId = requestAnimationFrame(() => {
                void flushWindowMove();
            });
        };

        const handleMouseDown = async (e: MouseEvent) => {
            if (e.button === 2) { // Right button
                e.preventDefault();
                e.stopPropagation();
                const start = {
                    x: e.screenX, y: e.screenY,
                    position: currentWindow.outerPosition().catch(error => {
                        console.error("[PetWindow] Failed to get window position:", error);
                        return null;
                    }),
                };
                dragStartPos = start;
                windowStartPos = null;
                hasMoved = false;
                rightClickStartRef.current = { x: e.clientX, y: e.clientY };

                const pos = await start.position;
                if (!pos || dragStartPos !== start) return;
                windowStartPos = pos;

                // Enter drag mode
                setIsDragMode(true);
                isDragModeRef.current = true;
            }
        };

        const handleMouseMove = (e: MouseEvent) => {
            if (dragStartPos) {
                const dx = e.screenX - dragStartPos.x;
                const dy = e.screenY - dragStartPos.y;

                // If moved more than 5px, consider it a drag
                if (Math.abs(dx) > 5 || Math.abs(dy) > 5) {
                    hasMoved = true;
                    if (!windowStartPos) return;

                    // Move window
                    const newX = windowStartPos.x + dx;
                    const newY = windowStartPos.y + dy;
                    scheduleWindowMove(newX, newY);
                }
            }
        };

        const handleMouseUp = async (e: MouseEvent) => {
            if (e.button === 2) {
                e.preventDefault();
                e.stopPropagation();

                const start = dragStartPos;
                const click = rightClickStartRef.current;
                if (!start || !click) return;

                // Release this gesture before any IPC. A new press may arrive
                // while the origin or final window position is still pending.
                setIsDragMode(false);
                isDragModeRef.current = false;
                dragStartPos = null;
                windowStartPos = null;
                pendingWindowPos = null;
                rightClickStartRef.current = null;
                if (moveRafId !== null) {
                    cancelAnimationFrame(moveRafId);
                    moveRafId = null;
                }

                if (!hasMoved) {
                    setContextMenu({ visible: true, x: click.x, y: click.y });
                    return;
                }

                const drop = ++latestDrop;
                const origin = await start.position;
                if (!origin || drop !== latestDrop || dragStartPos) return;
                const finalX = origin.x + (e.screenX - start.x);
                const finalY = origin.y + (e.screenY - start.y);
                try {
                    await currentWindow.setPosition(new PhysicalPosition(finalX, finalY));
                    if (drop !== latestDrop) return;
                    await saveGeometry({ position_x: finalX, position_y: finalY }, () => drop === latestDrop);
                } catch (error) {
                    console.error("[PetWindow] Failed to finalize position:", error);
                }
            }
        };

        const handleContextMenu = (e: MouseEvent) => {
            e.preventDefault();
            e.stopPropagation();
        };

        // Use capture phase to intercept before canvas
        document.addEventListener("mousedown", handleMouseDown, true);
        document.addEventListener("mousemove", handleMouseMove, true);
        document.addEventListener("mouseup", handleMouseUp, true);
        document.addEventListener("contextmenu", handleContextMenu, true);

        return () => {
            dragStartPos = null;
            pendingWindowPos = null;
            latestDrop++;
            if (moveRafId !== null) {
                cancelAnimationFrame(moveRafId);
            }
            document.removeEventListener("mousedown", handleMouseDown, true);
            document.removeEventListener("mousemove", handleMouseMove, true);
            document.removeEventListener("mouseup", handleMouseUp, true);
            document.removeEventListener("contextmenu", handleContextMenu, true);
        };
    }, [currentWindow, saveGeometry]);

    // Native pointerup for drag exit — removed, now handled in enterDragMode
    // useEffect(() => {
    //     const handler = () => {
    //         if (isDragModeRef.current) {
    //             setTimeout(exitDragMode, 100);
    //         }
    //     };
    //     document.addEventListener("pointerup", handler);
    //     return () => document.removeEventListener("pointerup", handler);
    // }, []);

    // Make PIXI canvas transparent via CSS injection + disable canvas pointer events for right-click
    useEffect(() => {
        const style = document.createElement("style");
        style.textContent = `
            * { margin: 0; padding: 0; box-sizing: border-box; }
            html, body, #root {
                width: 100%;
                height: 100%;
                background: transparent !important;
                overflow: hidden;
            }
            canvas {
                pointer-events: none;
                background: transparent !important;
                display: block;
            }
        `;
        document.head.appendChild(style);

        return () => {
            document.head.removeChild(style);
        };
    }, []);

    // Listen for toggle-chat-input from global shortcut
    useEffect(() => {
        const unlisten = events.toggleChatInput.listen(() => {
            setChatInputVisible(v => !v);
            setTimeout(() => inputRef.current?.focus(), 50);
        });
        return () => { unlisten.then(fn => fn()); };
    }, []);

    // exitDragMode removed — now handled inline in long press handler

    const handleSendChat = useCallback(async () => {
        if (!chatInput.trim()) return;
        setChatInput("");
        setChatInputVisible(false);
        await sendMessage(chatInput);
    }, [chatInput, sendMessage]);

    const handleKeyDown = useCallback((e: React.KeyboardEvent) => {
        if (e.nativeEvent.isComposing) return;
        if (e.key === "Enter") void handleSendChat();
        if (e.key === "Escape") setChatInputVisible(false);
    }, [handleSendChat]);

    const togglePersonaLock = useCallback(() => {
        if (!activeCharacter) return;
        const nextLocked = personaPolicy?.locked_character_id ? null : activeCharacter.id;
        void commands.setHarnessPersonaLock(nextLocked)
            .then((policy) => setPersonaPolicy(policy))
            .catch((error) => console.error("[PetWindow] Failed to update persona lock:", error));
    }, [activeCharacter, personaPolicy?.locked_character_id]);

    const toggleAutoSwitch = useCallback(() => {
        const nextEnabled = !(personaPolicy?.auto_switch_enabled ?? true);
        void commands.setHarnessAutoSwitch(nextEnabled)
            .then((policy) => setPersonaPolicy(policy))
            .catch((error) => console.error("[PetWindow] Failed to update auto switch:", error));
    }, [personaPolicy?.auto_switch_enabled]);

    const openChatInput = useCallback(() => {
        setChatInputVisible(true);
        setTimeout(() => inputRef.current?.focus(), 50);
    }, []);

    // Pats go into the notebook. A burst of clicks counts once.
    const lastTouch = useRef(0);
    const recordTouch = useCallback((event: React.MouseEvent) => {
        if (event.button !== 0 || isDragModeRef.current || isResizeModeRef.current) return;
        const now = Date.now();
        if (now - lastTouch.current < 1000) return;
        lastTouch.current = now;
        void commands.recordCompanionTouch().catch(() => {});
    }, []);

    const [weatherOn, setWeatherOn] = useState(() => readBooleanSetting(APP_SETTING_KEYS.memoryWeather, true));
    const [guestCandidates, setGuestCandidates] = useState<{ character_id: string; name: string }[]>([]);
    useEffect(() => {
        if (!contextMenu.visible) return;
        let disposed = false;
        void commands.listGuestCandidates()
            .then((list) => { if (!disposed && Array.isArray(list)) setGuestCandidates(list.slice(0, 4)); })
            .catch(() => {});
        return () => { disposed = true; };
    }, [contextMenu.visible]);

    const contextMenuItems = useMemo(() => [
        {
            label: t(isResizeMode ? "petStatus.menu.resize_exit" : "petStatus.menu.resize"),
            onClick: () => {
                setIsResizeMode(!isResizeMode);
                setContextMenu(m => ({ ...m, visible: false }));
            }
        },
        ...(activeCharacter ? [{
            label: t(personaPolicy?.locked_character_id ? "petStatus.menu.unlock" : "petStatus.menu.lock",
                { name: activeCharacter.name }),
            onClick: togglePersonaLock,
        }] : []),
        {
            label: `${(personaPolicy?.auto_switch_enabled ?? true) ? "✓ " : ""}${t("petStatus.menu.auto_switch")}`,
            onClick: toggleAutoSwitch,
        },
        { label: t("petStatus.menu.hide"), onClick: () => commands.hidePetWindow().catch(console.error) },
        ...guestCandidates.map((guest) => ({
            label: t("petStatus.menu.invite", { name: guest.name }),
            onClick: () => {
                void commands.openGuestPet(guest.character_id).catch(console.error);
                setContextMenu(m => ({ ...m, visible: false }));
            },
        })),
        {
            label: t(weatherOn ? "petStatus.menu.weather_off" : "petStatus.menu.weather_on"),
            onClick: () => {
                window.localStorage.setItem(APP_SETTING_KEYS.memoryWeather, String(!weatherOn));
                setWeatherOn(!weatherOn);
                setContextMenu(m => ({ ...m, visible: false }));
            },
        },
        {
            label: t("petStatus.menu.bookshelf"),
            onClick: () => {
                void events.showMainWindow.emit()
                    .then(() => events.bookshelfRequested.emit())
                    .catch(console.error);
            },
        },
        {
            label: t("petStatus.menu.open_main"),
            onClick: () => events.showMainWindow.emit().catch(console.error),
        },
    ], [activeCharacter, guestCandidates, weatherOn, isResizeMode, personaPolicy?.auto_switch_enabled, personaPolicy?.locked_character_id, t, toggleAutoSwitch, togglePersonaLock]);

    return (
        <div
            data-pet-power-mode={powerFrame.mode}
            data-pet-power-fps={powerFrame.fps}
            data-pet-power-paused={powerFrame.paused ? "true" : "false"}
            onPointerEnter={() => setHovered(true)}
            onPointerLeave={() => setHovered(false)}
            style={{ width: "100vw", height: "100vh", position: "relative", overflow: "hidden", background: "transparent" }}
        >
            <HarnessStatusPill snapshot={harnessState} mood={mood} expanded={hovered && !isResizeMode} />
            <HarnessQuotaRing
                quotas={harnessQuotas}
                activeHarness={harnessActive ? harnessState?.harness : null}
                visible={hovered || harnessActive || harnessQuotaLow}
            />
            {/* Drag overlay — always present but only visible in drag mode */}
            <div
                data-tauri-drag-region
                style={{
                    position: "absolute",
                    inset: 0,
                    zIndex: isDragMode ? 100 : -1,
                    pointerEvents: isDragMode ? "auto" : "none",
                    cursor: isDragMode ? "grab" : "default",
                    background: "transparent",
                }}
            >
                {isDragMode && (
                    <div className="paw-surface paw-toast" style={{ bottom: "16px" }}>{t("petStatus.dragging")}</div>
                )}
            </div>

            {/* Resize mode indicator and border */}
            {isResizeMode && (
                <>
                    <div style={{
                        position: "absolute",
                        inset: 0,
                        border: "2px dashed var(--paw-warn)",
                        borderRadius: "14px",
                        pointerEvents: "none",
                        zIndex: 150,
                    }} />

                    <div className="paw-surface paw-toast" style={{ top: "16px", zIndex: 200 }}>
                        {t("petStatus.resizing")}
                        <small>{t("petStatus.resizing_hint")}</small>
                    </div>
                </>
            )}

            {/* Wait for the saved scale before mounting the avatar. */}
            <div
                hidden={stageState !== "visible" || powerFrame.paused}
                onClick={recordTouch}
                style={{ position: "absolute", inset: 0, pointerEvents: isDragMode ? "none" : "auto" }}
            >
                {configLoaded && selectionReady && stageState !== "released" && !powerFrame.paused && <AvatarStage
                    model={stageModel}
                    backgroundAlpha={0}
                    displayMode="full"
                    gazeTracking={gazeTracking}
                    fixedSize={canvasSize ?? (stageModel?.kind === "vrm"
                        ? { width: window.innerWidth, height: window.innerHeight }
                        : undefined)}
                    scaleMultiplier={scaleMultiplier}
                    maxFps={frameLimit}
                    idle={powerFrame.mode === "idle" || powerFrame.mode === "battery-idle"}
                    onModelLoaded={handleModelLoaded}
                />}
            </div>

            {/* At rest the pet stands alone; hovering offers a small way to talk to it. */}
            {hovered && !chatInputVisible && !isResizeMode && !isDragMode && !contextMenu.visible && !isStreaming && (
                <button type="button" className="paw-surface paw-hint" onClick={openChatInput}
                    style={harnessQuotas.length > 0 ? { bottom: "64px" } : undefined}>
                    {t("petStatus.chat.placeholder")}
                </button>
            )}

            {/* Chat input overlay */}
            {chatInputVisible && (
                <div className="paw-input-layer"
                    onClick={(e) => { if (e.target === e.currentTarget) setChatInputVisible(false); }}
                >
                    <div className="paw-surface paw-input">
                        <input
                            ref={inputRef}
                            value={chatInput}
                            onChange={e => setChatInput(e.target.value)}
                            onKeyDown={handleKeyDown}
                            placeholder={t("petStatus.chat.placeholder")}
                            aria-label={t("petStatus.chat.placeholder")}
                            disabled={isStreaming}
                        />
                        <button
                            type="button"
                            onClick={handleSendChat}
                            disabled={isStreaming || !chatInput.trim()}
                            aria-label={t("petStatus.chat.send")}
                        >
                            <ArrowUp size={16} aria-hidden="true" />
                        </button>
                    </div>
                </div>
            )}

            {weatherOn && (
                <WeatherLayer
                    mood={mood?.kind ?? null}
                    harness={harnessState?.state ?? null}
                    paused={stageState !== "visible" || powerFrame.paused || powerFrame.mode === "battery-idle"}
                />
            )}
            <PetFeeding busy={isStreaming} onFeed={sendMessage} />
            <PetMoment quiet={stageState !== "visible" || powerFrame.paused || isStreaming || chatInputVisible || isResizeMode} />

            {/* Context menu */}
            <PetContextMenu
                visible={contextMenu.visible}
                x={contextMenu.x}
                y={contextMenu.y}
                onClose={() => setContextMenu(m => ({ ...m, visible: false }))}
                items={contextMenuItems}
            />
        </div>
    );
}
