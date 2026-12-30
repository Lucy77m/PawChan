import { describe, expect, it } from "vitest";
import { deformPoint, eyeFrames, isPartShown, meshPositions, NEUTRAL_POSE, type Pose } from "./deform";
import { LangcorePerformer } from "./LangcorePerformer";
import { gridIndices, textureCoordinates, viewTransform } from "./renderer";
import { classifyPart, parseRig } from "./rig";

const layer = (id: string, group: string, x: number, y: number, w: number, h: number, zIndex: number, extra = {}) => ({
    id, group, zIndex, src: `parts/${id}.png`, bounds: { x, y, w, h }, meshCols: 2, meshRows: 2, ...extra,
});

const rigJson = (extra: object = {}) => JSON.stringify({
    canvasWidth: 100,
    canvasHeight: 200,
    headPivot: [0.5, 0.3],
    neckPivot: [0.5, 0.4],
    mouthCenter: [0.5, 0.35],
    parts: [
        layer("eye_L_iris", "face", 55, 50, 8, 8, 4, { clipBy: "eye_L_sclera" }),
        layer("body_inner", "body", 20, 80, 60, 100, 0),
        layer("face_base", "head", 30, 30, 40, 50, 1),
        layer("eye_L_sclera", "face", 54, 50, 10, 10, 3),
        layer("eye_L_closed", "face", 54, 54, 10, 4, 5),
        layer("mouth_closed", "face", 45, 68, 10, 3, 6),
        layer("mouth_cavity", "face", 45, 67, 10, 6, 7),
        layer("ahoge", "hair", 45, 10, 10, 20, 8, { pivot: [0.5, 0.15] }),
        layer("prop_cup", "accessory", 0, 0, 5, 5, 9, { visible: false }),
    ],
    ...extra,
});

const pose = (change: Partial<Pose>): Pose => ({ ...NEUTRAL_POSE, sway: { ...NEUTRAL_POSE.sway }, ...change });

describe("LangCore rig", () => {
    it("accepts fractional and pixel pivots and orders visible parts", () => {
        const rig = parseRig(rigJson());
        expect(rig.head).toEqual({ x: 50, y: 60 });
        expect(rig.parts.map((part) => part.id)).not.toContain("prop_cup");
        expect(rig.parts[0].id).toBe("body_inner");
        expect(rig.parts.find((part) => part.id === "ahoge")?.pivot).toEqual({ x: 50, y: 30 });
        expect(parseRig(rigJson({ headPivot: [50, 60] })).head).toEqual({ x: 50, y: 60 });
        expect(rig.content).toEqual({ x: 20, y: 10, w: 60, h: 170 });
    });

    it("keeps only the file name of nested part paths", () => {
        const rig = parseRig(rigJson({ parts: [layer("face", "head", 0, 0, 10, 10, 0, { src: "./characters/a/parts/face.png" })] }));
        expect(rig.parts[0].file).toBe("face.png");
    });

    it("rejects rigs without drawable parts", () => {
        expect(() => parseRig(rigJson({ parts: [] }))).toThrow();
        expect(() => parseRig("[]")).toThrow();
    });

    it("classifies layers by name", () => {
        expect(classifyPart("eye_R_highlight_main", "face")).toBe("iris");
        expect(classifyPart("eye_R_lashes_upper", "face")).toBe("lashUpper");
        expect(classifyPart("mouth_lip_open", "face")).toBe("mouthOpen");
        expect(classifyPart("cat_ear_L", "accessory")).toBe("animalEar");
        expect(classifyPart("hair_side_R", "hair")).toBe("sideHair");
        expect(classifyPart("back_hair", "hair")).toBe("backHair");
        expect(classifyPart("hip_pouch_ribbon_L", "accessory")).toBe("ribbon");
        expect(classifyPart("neck_shadow", "body")).toBe("neck");
        expect(classifyPart("eye_R_starry", "face")).toBe("eyeStarry");
    });
});

describe("LangCore deformation", () => {
    const rig = parseRig(rigJson());
    const eyes = eyeFrames(rig);
    const part = (id: string) => rig.parts.find((candidate) => candidate.id === id)!;
    const move = (id: string, x: number, y: number, change: Partial<Pose>) =>
        deformPoint(x, y, { rig, pose: pose(change), part: part(id), eye: eyes.get(part(id).side) ?? null });

    it("draws sparkle eyes only for an excited pose", () => {
        const sparkle = { ...part("eye_L_iris"), kind: "eyeStarry" as const };
        expect(isPartShown(sparkle, pose({}), true, true, false)).toBe(false);
        expect(isPartShown(sparkle, pose({ starry: 1 }), true, true, false)).toBe(true);
        expect(isPartShown(sparkle, pose({ starry: 1, eyeOpenL: 0 }), true, true, false)).toBe(false);
        const actor = new LangcorePerformer(() => 0.5);
        expect(actor.update(0.05, null).starry).toBe(0);
        actor.playCue("excited");
        expect(actor.update(0.05, null).starry).toBe(1);
    });

    it("moves the top of the neck with the head and leaves its base in place", () => {
        const necked = parseRig(rigJson({ parts: [
            layer("body_inner", "body", 20, 80, 60, 100, 0),
            layer("neck_shadow", "body", 45, 70, 10, 30, 1, { clipBy: "body_inner" }),
        ] }));
        expect(necked.parts.map((candidate) => candidate.bendsNeck)).toEqual([true, true]);
        const moved = (index: number, y: number) =>
            deformPoint(50, y, { rig: necked, pose: pose({ angleX: 1 }), part: necked.parts[index], eye: null }).x;
        expect(moved(1, 80)).toBeGreaterThan(50.5);
        expect(moved(0, 80)).toBeCloseTo(moved(1, 80));
        expect(moved(0, 180)).toBeCloseTo(50);
    });

    it("keeps sparkle eyes on the head", () => {
        const starry = parseRig(rigJson({ parts: [layer("eye_L_starry", "face", 55, 50, 8, 8, 0)] }));
        expect(starry.parts[0].space).toBe("head");
    });

    it("leaves the neutral pose untouched", () => {
        const context = { rig, pose: pose({}), part: part("face_base"), eye: null };
        const vertices = meshPositions(part("face_base"), context, new Float32Array(18));
        expect(Array.from(vertices.slice(0, 4))).toEqual([30, 30, 50, 30]);
        expect(Array.from(vertices.slice(-2))).toEqual([70, 80]);
    });

    it("moves nearer layers further on head turns", () => {
        const face = move("face_base", 50, 50, { angleX: 1 }).x - 50;
        const iris = move("eye_L_iris", 50, 50, { angleX: 1 }).x - 50;
        expect(face).toBeGreaterThan(0);
        expect(iris).toBeGreaterThan(face);
        expect(move("body_inner", 50, 180, { angleX: 1 })).toEqual({ x: 50, y: 180 });
    });

    it("squashes the eye toward its lid and swaps in the closed sprite", () => {
        const open = move("eye_L_sclera", 59, 50, {}).y;
        const half = move("eye_L_sclera", 59, 50, { eyeOpenL: 0.5 }).y;
        expect(half).toBeGreaterThan(open);
        const shown = (id: string, change: Partial<Pose>) => isPartShown(part(id), pose(change), true, true, false);
        expect(shown("eye_L_closed", {})).toBe(false);
        expect(shown("eye_L_closed", { eyeOpenL: 0 })).toBe(true);
        expect(shown("eye_L_iris", { eyeOpenL: 0 })).toBe(false);
    });

    it("shows either the closed or the open mouth", () => {
        const shown = (id: string, mouthOpen: number) => isPartShown(part(id), pose({ mouthOpen }), true, true, false);
        expect([shown("mouth_closed", 0), shown("mouth_cavity", 0)]).toEqual([true, false]);
        expect([shown("mouth_closed", 0.6), shown("mouth_cavity", 0.6)]).toEqual([false, true]);
    });

    it("bends hair tips more than roots", () => {
        const sway = { ...NEUTRAL_POSE.sway, ahoge: 1 };
        const root = move("ahoge", 50, 30, { sway }).x - 50;
        const tip = move("ahoge", 50, 10, { sway }).x - 50;
        expect(root).toBe(0);
        expect(tip).toBeGreaterThan(0);
    });
});

describe("LangCore performer", () => {
    it("blinks, follows the pointer and opens its mouth to speech", () => {
        const actor = new LangcorePerformer(() => 0);
        let lowest = 1;
        for (let i = 0; i < 200; i++) lowest = Math.min(lowest, actor.update(1 / 60, null).eyeOpenL);
        expect(lowest).toBeLessThan(0.15);

        for (let i = 0; i < 60; i++) actor.update(1 / 60, { x: 1, y: 0 });
        expect(actor.update(1 / 60, { x: 1, y: 0 }).angleX).toBeGreaterThan(0.6);

        actor.updateSpeech({ amplitude: 0.5, lowFreqEnergy: 0, highFreqEnergy: 0 });
        expect(actor.update(0.05, null).mouthOpen).toBeGreaterThan(0.5);
        let pose = actor.update(0.1, null);
        for (let i = 0; i < 30; i++) pose = actor.update(0.05, null);
        expect(pose.mouthOpen).toBe(0);
    });

    it("shows worry for concerned cues and returns to calm", () => {
        const actor = new LangcorePerformer(() => 0.9);
        actor.playCue("concerned");
        let pose = actor.update(0.1, null);
        for (let i = 0; i < 10; i++) pose = actor.update(0.1, null);
        expect(pose.browTilt).toBeGreaterThan(0.5);
        for (let i = 0; i < 90; i++) pose = actor.update(0.1, null);
        expect(pose.browTilt).toBeLessThan(0.05);
    });

    it("keeps springs bounded at very low frame rates", () => {
        const actor = new LangcorePerformer(() => 0.5);
        for (let i = 0; i < 200; i++) {
            const pose = actor.update(0.1, { x: i % 2 ? 1 : -1, y: 0 });
            expect(Object.values(pose.sway).every((value) => Math.abs(value) <= 1.5)).toBe(true);
        }
    });
});

describe("LangCore renderer maths", () => {
    const rig = parseRig(rigJson());

    it("maps cropped and full-canvas textures", () => {
        const face = rig.parts.find((part) => part.id === "face_base")!;
        const cropped = textureCoordinates(face, rig, { width: 40, height: 50 });
        expect([cropped[0], cropped[1], cropped[16], cropped[17]]).toEqual([0, 0, 1, 1]);
        const full = textureCoordinates(face, rig, { width: 100, height: 200 });
        expect(full[0]).toBeCloseTo(0.3);
        expect(full[17]).toBeCloseTo(0.4);
    });

    it("builds two triangles per cell", () => {
        expect(Array.from(gridIndices(1, 1))).toEqual([0, 1, 2, 2, 1, 3]);
    });

    it("rests the framed box on the bottom edge", () => {
        const [sx, sy, tx, ty] = viewTransform({ x: 0, y: 0, w: 100, h: 200 }, 200, 400, 1);
        expect(100 * sx + tx).toBeCloseTo(1);
        expect(200 * sy + ty).toBeCloseTo(-1);
        expect(0 * sy + ty).toBeCloseTo(1);
    });
});
