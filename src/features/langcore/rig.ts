// pattern: Functional Core
//! Clean-room reader for the public LangCore `rig.json` layout. Behaviour is
//! derived from part names and pivots; no third-party renderer code is used.

export type Point = { x: number; y: number };

export type PartKind =
    | "eyeWhite" | "iris" | "eyeStarry" | "lashUpper" | "lashLower" | "crease" | "eyeClosed"
    | "mouthClosed" | "mouthPout" | "mouthOpen" | "brow" | "nose" | "face"
    | "ear" | "animalEar" | "bangs" | "sideHair" | "backHair" | "ahoge"
    | "tail" | "wing" | "skirt" | "ribbon" | "arm" | "neck" | "body" | "accessory";

export type Side = "L" | "R" | null;

export type LangcorePart = {
    id: string;
    file: string;
    x: number;
    y: number;
    w: number;
    h: number;
    pivot: Point;
    zIndex: number;
    opacity: number;
    clipBy: string | null;
    cols: number;
    rows: number;
    kind: PartKind;
    side: Side;
    /** Head parts follow head turns; body parts only follow the body. */
    space: "head" | "body";
    /** The neck, and the layer that clips it, bend toward the head near the chin. */
    bendsNeck: boolean;
};

export type LangcoreRig = {
    width: number;
    height: number;
    head: Point;
    neck: Point;
    mouth: Point;
    parts: LangcorePart[];
    /** Union of visible parts, used to frame the character without empty margins. */
    content: { x: number; y: number; w: number; h: number };
    headSize: { w: number; h: number };
};

const HEAD_KINDS: ReadonlySet<PartKind> = new Set([
    "eyeWhite", "iris", "eyeStarry", "lashUpper", "lashLower", "crease", "eyeClosed", "mouthClosed", "mouthPout",
    "mouthOpen", "brow", "nose", "face", "ear", "animalEar", "bangs", "sideHair", "backHair", "ahoge",
]);

export function classifyPart(id: string, group: string): PartKind {
    const tokens = id.toLowerCase().split(/[_\-.\s]+/);
    const has = (...names: string[]) => names.some((name) => tokens.includes(name));
    if (has("eye", "eyes")) {
        if (has("sclera", "white")) return "eyeWhite";
        // Sparkle eyes are an alternate expression drawn over the normal iris.
        if (has("starry", "star", "sparkle")) return "eyeStarry";
        if (has("iris", "highlight", "pupil")) return "iris";
        if (has("lashes", "lash")) return has("lower") ? "lashLower" : "lashUpper";
        if (has("crease")) return "crease";
        if (has("closed")) return "eyeClosed";
    }
    if (has("mouth")) {
        if (has("closed")) return "mouthClosed";
        if (has("pout")) return "mouthPout";
        return "mouthOpen";
    }
    if (has("brow", "eyebrow")) return "brow";
    if (has("nose")) return "nose";
    if (has("face")) return "face";
    if (has("ear", "ears")) return has("cat", "animal", "fox", "bunny", "rabbit", "dog") ? "animalEar" : "ear";
    if (has("bang", "bangs")) return "bangs";
    if (has("ahoge")) return "ahoge";
    if (has("hair")) return has("back") ? "backHair" : has("front") ? "bangs" : "sideHair";
    if (has("tail")) return "tail";
    if (has("wing", "wings")) return "wing";
    if (has("skirt")) return "skirt";
    if (has("ribbon", "ribbons")) return "ribbon";
    if (has("arm", "hand")) return "arm";
    if (has("neck")) return "neck";
    if (group === "hair") return "sideHair";
    if (group === "accessory") return "accessory";
    return "body";
}

function side(id: string): Side {
    const match = /(?:^|[_\-.])([LR])(?:[_\-.]|$)/.exec(id);
    return match ? (match[1] as "L" | "R") : null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === "object" && value !== null && !Array.isArray(value);
}

function number(value: unknown, fallback: number): number {
    return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}

/** Template packs store pivots as 0..1 fractions; newer packs store canvas pixels. */
function point(value: unknown, width: number, height: number, fallback: Point): Point {
    if (!Array.isArray(value) || value.length < 2) return fallback;
    const [x, y] = value;
    if (typeof x !== "number" || typeof y !== "number" || !Number.isFinite(x) || !Number.isFinite(y)) return fallback;
    return Math.abs(x) <= 2 && Math.abs(y) <= 2 ? { x: x * width, y: y * height } : { x, y };
}

const grid = (value: unknown) => Math.max(1, Math.min(16, Math.round(number(value, 8))));

export function parseRig(json: string): LangcoreRig {
    const raw: unknown = JSON.parse(json);
    if (!isRecord(raw) || !Array.isArray(raw.parts)) throw new Error("Invalid LangCore rig");
    const width = number(raw.canvasWidth, 0);
    const height = number(raw.canvasHeight, 0);
    if (width <= 0 || height <= 0) throw new Error("Invalid LangCore canvas size");

    const head = point(raw.headPivot, width, height, { x: width / 2, y: height * 0.3 });
    const neck = point(raw.neckPivot, width, height, { x: head.x, y: head.y + height * 0.08 });
    const mouth = point(raw.mouthCenter, width, height, { x: head.x, y: head.y + height * 0.02 });

    const parts: LangcorePart[] = [];
    raw.parts.forEach((entry, index) => {
        if (!isRecord(entry) || !isRecord(entry.bounds) || entry.visible === false) return;
        const id = typeof entry.id === "string" ? entry.id : "";
        const src = typeof entry.src === "string" ? entry.src : "";
        const file = src.slice(src.lastIndexOf("/") + 1);
        const x = number(entry.bounds.x, NaN);
        const y = number(entry.bounds.y, NaN);
        const w = number(entry.bounds.w, 0);
        const h = number(entry.bounds.h, 0);
        if (!id || !file || !Number.isFinite(x) || !Number.isFinite(y) || w <= 0 || h <= 0) return;
        const group = typeof entry.group === "string" ? entry.group : "";
        const kind = classifyPart(id, group);
        const center = { x: x + w / 2, y: y + h / 2 };
        const headSpace = HEAD_KINDS.has(kind)
            || ((kind === "accessory" || kind === "ribbon")
                && (group === "head" || group === "face" || center.y < neck.y));
        parts.push({
            id,
            file,
            x,
            y,
            w,
            h,
            pivot: point(entry.pivot, width, height, center),
            zIndex: number(entry.zIndex, index),
            opacity: Math.max(0, Math.min(1, number(entry.opacity, 1))),
            clipBy: typeof entry.clipBy === "string" ? entry.clipBy : null,
            cols: grid(entry.meshCols),
            rows: grid(entry.meshRows),
            kind,
            side: side(id),
            space: headSpace ? "head" : "body",
            bendsNeck: kind === "neck",
        });
    });
    if (parts.length === 0) throw new Error("LangCore rig has no visible parts");
    parts.sort((a, b) => a.zIndex - b.zIndex);
    // Moving a neck layer without its mask would double the neck outline.
    const masks = new Set(parts.filter((part) => part.kind === "neck").map((part) => part.clipBy));
    for (const part of parts) if (masks.has(part.id) && part.space === "body") part.bendsNeck = true;

    const left = Math.max(0, Math.min(...parts.map((part) => part.x)));
    const top = Math.max(0, Math.min(...parts.map((part) => part.y)));
    const right = Math.min(width, Math.max(...parts.map((part) => part.x + part.w)));
    const bottom = Math.min(height, Math.max(...parts.map((part) => part.y + part.h)));
    const face = parts.find((part) => part.kind === "face");

    return {
        width,
        height,
        head,
        neck,
        mouth,
        parts,
        content: { x: left, y: top, w: Math.max(1, right - left), h: Math.max(1, bottom - top) },
        headSize: { w: face?.w ?? width * 0.26, h: face?.h ?? height * 0.24 },
    };
}
