// pattern: Functional Core
//! Turns chat cues, speech and the pointer into a pose over time.
import { browserSpeechPhase } from "@/core/services/browser-speech-timing";
import type { AudioAnalysis } from "@/lib/audio-player";
import type { IdleBehavior } from "@/lib/generated/ipc";
import type { AvatarPerformer } from "../avatar/useAvatarPerformance";
import { NEUTRAL_POSE, type Pose, type SwayKey } from "./deform";

type Expression = { eyes: number; browRaise: number; browTilt: number; tilt: number; pout: number; look: number; starry: number };

const CALM: Expression = { eyes: 1, browRaise: 0, browTilt: 0, tilt: 0, pout: 0, look: 0, starry: 0 };

const EXPRESSIONS: ReadonlyArray<readonly [RegExp, Partial<Expression>]> = [
    [/concern|worr|sad|anxious|upset/i, { browTilt: 0.9, browRaise: 0.1, eyes: 0.85, pout: 1, look: 0.25 }],
    [/angry|annoy/i, { browTilt: -0.9, eyes: 0.8, pout: 1 }],
    [/excite|amazed|sparkl|starry/i, { browRaise: 0.9, starry: 1 }],
    [/surpris|shock/i, { browRaise: 0.9, eyes: 1.0 }],
    [/happy|joy|encourag|cheer|proud|smile|laugh/i, { browRaise: 0.4, eyes: 0.72, tilt: 0.35 }],
    [/listen|think|curious|question/i, { browRaise: 0.2, tilt: -0.3 }],
    [/shy|embarrass/i, { eyes: 0.7, browTilt: 0.4, look: 0.5, tilt: 0.3 }],
    [/sleep|tired|yawn/i, { eyes: 0.35, look: 0.3 }],
];

export function expressionFor(cue: string): Expression {
    const match = EXPRESSIONS.find(([pattern]) => pattern.test(cue));
    return match ? { ...CALM, ...match[1] } : CALM;
}

type Spring = { value: number; velocity: number };

const SPRINGS: Record<SwayKey, { stiffness: number; damping: number; drive: number; idle: number }> = {
    hair: { stiffness: 46, damping: 6.5, drive: 0.55, idle: 0.12 },
    ahoge: { stiffness: 80, damping: 4.5, drive: 0.9, idle: 0.14 },
    ear: { stiffness: 130, damping: 9, drive: 0.5, idle: 0.04 },
    tail: { stiffness: 18, damping: 3.5, drive: 0.4, idle: 0.55 },
    cloth: { stiffness: 36, damping: 5.5, drive: 0.4, idle: 0.1 },
};

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));
const ease = (from: number, to: number, rate: number, dt: number) => from + (to - from) * (1 - Math.exp(-rate * dt));

export class LangcorePerformer implements AvatarPerformer {
    private time = 0;
    private expression = CALM;
    private expressionLeft = 0;
    private nextBlink: number;
    private blinkAge = Infinity;
    private level = 0;
    private levelAge = Infinity;
    /** Lid opening before blinks are applied. */
    private eyes = 1;
    private glance: { x: number; left: number } | null = null;
    private nodLeft = 0;
    private pose: Pose = { ...NEUTRAL_POSE, sway: { ...NEUTRAL_POSE.sway } };
    private springs: Record<SwayKey, Spring> = {
        hair: { value: 0, velocity: 0 }, ahoge: { value: 0, velocity: 0 }, ear: { value: 0, velocity: 0 },
        tail: { value: 0, velocity: 0 }, cloth: { value: 0, velocity: 0 },
    };

    constructor(private readonly random: () => number = Math.random) {
        this.nextBlink = 1.5 + random() * 3;
    }

    playCue(cue: string) {
        this.expression = expressionFor(cue);
        this.expressionLeft = this.expression === CALM ? 0 : 6;
    }

    resolveInteractionSemanticCue(_gesture: string, hitArea: string) {
        return /head/i.test(hitArea) ? "happy" : "surprised";
    }

    /** A click on the character. */
    tap() {
        this.playCue("happy");
        this.expressionLeft = 1.6;
        this.springs.ahoge.velocity += 9;
        this.springs.ear.velocity += 5;
        this.nodLeft = 0.45;
    }

    playIdleBehavior(behavior: IdleBehavior) {
        const duration = "params" in behavior && behavior.params && "duration_ms" in behavior.params
            ? Number((behavior.params as { duration_ms: number }).duration_ms) / 1000
            : 2;
        if (/look/i.test(behavior.type)) {
            const direction = (behavior as { params?: { direction?: number | null } }).params?.direction;
            this.glance = { x: clamp(direction ?? (this.random() < 0.5 ? -1 : 1), -1, 1), left: clamp(duration, 0.5, 8) };
        } else if (/nod|bounce|stretch/i.test(behavior.type)) {
            this.nodLeft = 0.6;
        }
    }

    updateSpeech(analysis: AudioAnalysis) {
        this.level = clamp((analysis.amplitude - 0.014) * 2.6, 0, 1);
        this.levelAge = 0;
    }

    update(dt: number, gaze: { x: number; y: number } | null): Pose {
        const step = clamp(Number.isFinite(dt) ? dt : 0, 0, 0.1);
        this.time += step;
        const time = this.time;

        if (this.expressionLeft > 0) {
            this.expressionLeft -= step;
            if (this.expressionLeft <= 0) this.expression = CALM;
        }
        const expression = this.expression;

        // Blinks: close and reopen in 160 ms.
        this.nextBlink -= step;
        if (this.nextBlink <= 0) {
            this.blinkAge = 0;
            this.nextBlink = 2 + this.random() * 4;
        }
        this.blinkAge += step;
        const blink = this.blinkAge < 0.16 ? Math.abs(this.blinkAge / 0.08 - 1) : 1;

        if (this.glance) {
            this.glance.left -= step;
            if (this.glance.left <= 0) this.glance = null;
        }
        const wander = Math.sin(time * 0.37) * 0.22 + Math.sin(time * 0.83) * 0.09;
        const lookX = gaze ? gaze.x : this.glance ? this.glance.x * 0.8 : wander + expression.look * 0.6;
        const lookY = gaze ? gaze.y : Math.sin(time * 0.29) * 0.1 + expression.look * 0.5;

        this.nodLeft = Math.max(0, this.nodLeft - step);
        const nod = this.nodLeft > 0 ? Math.sin(this.nodLeft * 14) * this.nodLeft * 1.6 : 0;

        const previous = this.pose.angleX;
        const angleX = ease(previous, clamp(lookX * 0.75, -1, 1), 5, step);
        const angleY = ease(this.pose.angleY, clamp(lookY * 0.6 + nod, -1, 1), 7, step);
        const velocity = step > 0 ? (angleX - previous) / step : 0;

        this.levelAge += step;
        const phase = browserSpeechPhase();
        let target = this.levelAge > 0.18 ? 0 : this.level;
        if (phase !== null && target === 0) target = 0.55 * (0.5 + 0.5 * Math.sin(phase * 29 + Math.sin(phase * 9)));
        const mouth = ease(this.pose.mouthOpen, target, target > this.pose.mouthOpen ? 34 : 20, step);

        const breeze = Math.sin(time * 1.3) * 0.6 + Math.sin(time * 2.9 + 1.2) * 0.4;
        const sway = { ...this.pose.sway };
        for (const key of Object.keys(SPRINGS) as SwayKey[]) {
            const config = SPRINGS[key];
            const spring = this.springs[key];
            const rest = breeze * config.idle - velocity * config.drive * 0.3;
            // Semi-implicit integration in small steps stays stable at low frame rates.
            const slices = Math.max(1, Math.ceil(step / 0.016));
            for (let slice = 0; slice < slices; slice++) {
                const h = step / slices;
                spring.velocity += ((rest - spring.value) * config.stiffness - spring.velocity * config.damping) * h;
                spring.value += spring.velocity * h;
            }
            sway[key] = clamp(spring.value, -1.5, 1.5);
        }

        this.eyes = ease(this.eyes, expression.eyes, 12, step);
        const open = clamp(this.eyes * blink, 0, 1);

        this.pose = {
            angleX,
            angleY,
            angleZ: ease(this.pose.angleZ, expression.tilt * 0.5 + Math.sin(time * 0.43) * 0.08 + angleX * 0.12, 3, step),
            bodyX: ease(this.pose.bodyX, angleX * 0.35 + Math.sin(time * 0.6) * 0.1, 2, step),
            breath: 0.5 + 0.5 * Math.sin(time * 1.9),
            eyeOpenL: open,
            eyeOpenR: open,
            gazeX: ease(this.pose.gazeX, clamp(lookX, -1, 1), 14, step),
            gazeY: ease(this.pose.gazeY, clamp(lookY, -1, 1), 14, step),
            mouthOpen: mouth < 0.001 ? 0 : mouth,
            pout: ease(this.pose.pout, expression.pout, 8, step),
            starry: expression.starry,
            browRaise: ease(this.pose.browRaise, expression.browRaise, 8, step),
            browTilt: ease(this.pose.browTilt, expression.browTilt, 8, step),
            sway,
        };
        return this.pose;
    }
}
