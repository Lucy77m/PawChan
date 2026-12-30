// pattern: Functional Core
//! Vertex deformation for layered parts: facial features, secondary motion,
//! pseudo-3D head turns and breathing. All inputs are canvas pixels.
import type { LangcorePart, LangcoreRig, PartKind, Point, Side } from "./rig";

export type SwayKey = "hair" | "ahoge" | "ear" | "tail" | "cloth";

export type Pose = {
    /** Head turn, -1..1. Positive looks to the viewer's right / down. */
    angleX: number;
    angleY: number;
    /** Head tilt, -1..1. */
    angleZ: number;
    bodyX: number;
    breath: number;
    eyeOpenL: number;
    eyeOpenR: number;
    gazeX: number;
    gazeY: number;
    mouthOpen: number;
    pout: number;
    /** Above 0.5 the sparkle-eye layers are drawn. */
    starry: number;
    browRaise: number;
    /** Positive lifts the inner brow ends (worried), negative lowers them. */
    browTilt: number;
    sway: Record<SwayKey, number>;
};

export const NEUTRAL_POSE: Pose = {
    angleX: 0, angleY: 0, angleZ: 0, bodyX: 0, breath: 0,
    eyeOpenL: 1, eyeOpenR: 1, gazeX: 0, gazeY: 0,
    mouthOpen: 0, pout: 0, starry: 0, browRaise: 0, browTilt: 0,
    sway: { hair: 0, ahoge: 0, ear: 0, tail: 0, cloth: 0 },
};

/** Below this the closed-eye sprite replaces the open eye. */
export const EYE_CLOSED_AT = 0.15;
/** Above this the open-mouth layers replace the closed mouth. */
export const MOUTH_OPEN_AT = 0.1;

/** Parallax depth of each layer when the head turns. */
const DEPTH: Partial<Record<PartKind, number>> = {
    backHair: -0.45, animalEar: 0.25, ear: 0.15, face: 1, eyeWhite: 1.45, iris: 1.45, eyeStarry: 1.45, lashUpper: 1.5,
    lashLower: 1.45, crease: 1.45, eyeClosed: 1.45, brow: 1.6, nose: 1.9, mouthClosed: 1.4, mouthPout: 1.4,
    mouthOpen: 1.4, sideHair: 1.15, bangs: 1.75, ahoge: 0.9, accessory: 1.1, ribbon: 0.6,
};

const SWAY: Partial<Record<PartKind, { key: SwayKey; amount: number }>> = {
    bangs: { key: "hair", amount: 0.06 },
    sideHair: { key: "hair", amount: 0.09 },
    backHair: { key: "hair", amount: 0.07 },
    ahoge: { key: "ahoge", amount: 0.2 },
    animalEar: { key: "ear", amount: 0.09 },
    tail: { key: "tail", amount: 0.14 },
    wing: { key: "tail", amount: 0.05 },
    skirt: { key: "cloth", amount: 0.035 },
    ribbon: { key: "cloth", amount: 0.1 },
};

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));

export function eyeOpening(pose: Pose, side: Side): number {
    return clamp(side === "L" ? pose.eyeOpenL : side === "R" ? pose.eyeOpenR : (pose.eyeOpenL + pose.eyeOpenR) / 2, 0, 1);
}

/** Whether a layer is drawn at all in this pose. */
export function isPartShown(part: LangcorePart, pose: Pose, hasClosedEyes: boolean, hasClosedMouth: boolean, hasPout: boolean): boolean {
    switch (part.kind) {
        case "eyeClosed":
            return eyeOpening(pose, part.side) < EYE_CLOSED_AT;
        case "eyeStarry":
            return pose.starry > 0.5 && eyeOpening(pose, part.side) >= EYE_CLOSED_AT;
        case "eyeWhite":
        case "iris":
        case "lashUpper":
        case "lashLower":
            return !hasClosedEyes || eyeOpening(pose, part.side) >= EYE_CLOSED_AT;
        case "mouthOpen":
            return pose.mouthOpen >= MOUTH_OPEN_AT || (!hasClosedMouth && !hasPout);
        case "mouthPout":
            return pose.mouthOpen < MOUTH_OPEN_AT && (pose.pout > 0.5 || !hasClosedMouth);
        case "mouthClosed":
            return pose.mouthOpen < MOUTH_OPEN_AT && (pose.pout <= 0.5 || !hasPout);
        default:
            return true;
    }
}

/** The eye a feature belongs to, so lids squash toward a shared line. */
export type EyeFrame = { center: Point; height: number };

export type DeformContext = {
    rig: LangcoreRig;
    pose: Pose;
    part: LangcorePart;
    eye: EyeFrame | null;
};

function rotate(x: number, y: number, about: Point, angle: number): Point {
    if (angle === 0) return { x, y };
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const dx = x - about.x;
    const dy = y - about.y;
    return { x: about.x + dx * cos - dy * sin, y: about.y + dx * sin + dy * cos };
}

function feature(x: number, y: number, { rig, pose, part, eye }: DeformContext): Point {
    const open = eyeOpening(pose, part.side);
    switch (part.kind) {
        case "eyeWhite":
        case "iris":
        case "eyeStarry":
        case "lashLower": {
            let px = x;
            let py = y;
            if ((part.kind === "iris" || part.kind === "eyeStarry") && eye) {
                px += pose.gazeX * eye.height * 0.16;
                py += pose.gazeY * eye.height * 0.1;
            }
            if (eye && part.kind !== "lashLower") {
                const lid = eye.center.y + eye.height * 0.28;
                py = lid + (py - lid) * Math.max(open, 0.05);
            }
            return { x: px, y: py };
        }
        case "lashUpper":
            return { x, y: y + (1 - open) * (eye?.height ?? part.h) * 0.68 };
        case "brow": {
            const center = { x: part.x + part.w / 2, y: part.y + part.h / 2 };
            // Inner ends sit toward the face centre.
            const inward = center.x < rig.head.x ? -1 : 1;
            const turned = rotate(x, y, center, inward * pose.browTilt * 0.22);
            return { x: turned.x, y: turned.y - pose.browRaise * part.h * 0.6 };
        }
        case "mouthOpen": {
            if (pose.mouthOpen < MOUTH_OPEN_AT) return { x, y };
            const height = 0.35 + 0.65 * clamp(pose.mouthOpen, 0, 1);
            return { x, y: rig.mouth.y + (y - rig.mouth.y) * height };
        }
        default:
            return { x, y };
    }
}

/** Tips move further than roots, whichever way the layer hangs. */
function secondary(x: number, y: number, part: LangcorePart, pose: Pose): number {
    const sway = SWAY[part.kind];
    if (!sway) return 0;
    const reach = Math.max(
        1,
        Math.hypot(Math.max(part.pivot.x - part.x, part.x + part.w - part.pivot.x),
            Math.max(part.pivot.y - part.y, part.y + part.h - part.pivot.y)),
    );
    const distance = clamp(Math.hypot(x - part.pivot.x, y - part.pivot.y) / reach, 0, 1);
    return pose.sway[sway.key] * distance * distance * reach * sway.amount;
}

function headTurn(x: number, y: number, rig: LangcoreRig, pose: Pose, depth: number, follow: number): Point {
    const squash = 1 - 0.035 * Math.abs(pose.angleX) * follow;
    const px = rig.head.x + (x - rig.head.x) * squash + pose.angleX * depth * rig.headSize.w * 0.05 * follow;
    const py = y + pose.angleY * depth * rig.headSize.h * 0.03 * follow;
    return rotate(px, py, rig.neck, pose.angleZ * 0.14 * follow);
}

export function deformPoint(x: number, y: number, context: DeformContext): Point {
    const { rig, pose, part } = context;
    const shaped = feature(x, y, context);
    let px = shaped.x + secondary(x, y, part, pose);
    let py = shaped.y;

    if (part.space === "head") {
        // Long hair keeps following the head less the further it hangs.
        const hanging = part.kind === "backHair" || part.kind === "sideHair";
        const follow = hanging && y > rig.neck.y
            ? Math.max(0.25, 1 - (y - rig.neck.y) / (rig.height * 0.3))
            : 1;
        ({ x: px, y: py } = headTurn(px, py, rig, pose, DEPTH[part.kind] ?? 1, follow));
    } else if (part.bendsNeck) {
        // The hidden top of the neck moves with the chin; its base stays on the shoulders.
        // The weight depends only on height, so the neck and its mask stay aligned.
        const weight = clamp(1 - (y - rig.neck.y) / (rig.headSize.h * 0.25), 0, 1);
        const turned = headTurn(px, py, rig, pose, DEPTH.face ?? 1, 1);
        px += (turned.x - px) * weight;
        py += (turned.y - py) * weight;
    }

    const bottom = rig.content.y + rig.content.h;
    const rise = clamp((bottom - py) / Math.max(1, bottom - rig.neck.y), 0, 1);
    py -= pose.breath * rig.height * 0.005 * rise;
    return rotate(px, py, { x: rig.width / 2, y: bottom }, pose.bodyX * 0.018);
}

/** Grid vertices in row order, `(cols + 1) * (rows + 1)` pairs. */
export function meshPositions(part: LangcorePart, context: DeformContext, out: Float32Array): Float32Array {
    let index = 0;
    for (let row = 0; row <= part.rows; row++) {
        const y = part.y + (part.h * row) / part.rows;
        for (let col = 0; col <= part.cols; col++) {
            const moved = deformPoint(part.x + (part.w * col) / part.cols, y, context);
            out[index++] = moved.x;
            out[index++] = moved.y;
        }
    }
    return out;
}

export function eyeFrames(rig: LangcoreRig): Map<Side, EyeFrame> {
    const frames = new Map<Side, EyeFrame>();
    for (const part of rig.parts) {
        if (part.kind !== "eyeWhite") continue;
        frames.set(part.side, { center: { x: part.x + part.w / 2, y: part.y + part.h / 2 }, height: part.h });
    }
    return frames;
}
