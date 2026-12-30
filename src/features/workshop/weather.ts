// pattern: Functional Core
//! Memory weather: a few slow particles that colour the pet's air with how the day went. Profiles
//! are adapted from FEIXUE `companions/memory_weather.py` and `pet/weather_overlay.py`
//! (MIT, Copyright (c) 2026 Lucy77m).
import type { HarnessState, MoodKind } from "@/lib/generated/ipc";

export type Weather = "clear" | "rain" | "stars" | "warm" | "gentle" | "fog";
export type Shape = "line" | "dot" | "star" | "ring";

export interface Profile {
    readonly shape: Shape;
    readonly colors: readonly string[];
    /** Pixels per second. */
    readonly drift: readonly [number, number];
    readonly count: readonly [number, number];
    readonly size: readonly [number, number];
    /** Seconds. */
    readonly life: readonly [number, number];
    /** Distance from the middle of the window where particles appear. */
    readonly spread: number;
}

export const PROFILES: Record<Exclude<Weather, "clear">, Profile> = {
    rain: { shape: "line", colors: ["#8899bb", "#7788aa", "#99aabb"], drift: [15, 80], count: [6, 10], size: [6, 12], life: [2, 3.5], spread: 140 },
    fog: { shape: "dot", colors: ["#aaa8a0", "#bbb9b2", "#9e9c94"], drift: [12, 2], count: [3, 5], size: [8, 16], life: [5, 8], spread: 160 },
    stars: { shape: "star", colors: ["#ffc452", "#ffe08a", "#ffd060"], drift: [3, -8], count: [4, 7], size: [2.5, 4.5], life: [4, 7], spread: 130 },
    warm: { shape: "ring", colors: ["#f0a080", "#f0b890", "#e89878"], drift: [5, -3], count: [5, 8], size: [2, 5], life: [3, 5], spread: 110 },
    gentle: { shape: "dot", colors: ["#88c4a0", "#90d0a8", "#78b898"], drift: [2, -1.5], count: [3, 5], size: [2, 4], life: [4, 7], spread: 100 },
};

const FLOW_STATES: readonly HarnessState[] = ["coding", "running_tool", "subagent_juggle"];
const NIGHT_FROM = 23 * 60 + 30;
const NIGHT_UNTIL = 5 * 60;

/** The first rule that applies wins: late night, then trouble, then relief, then steady work. */
export function pickWeather(now: Date, mood: MoodKind | null, harness: HarnessState | null): Weather {
    const minutes = now.getHours() * 60 + now.getMinutes();
    if (minutes >= NIGHT_FROM || minutes < NIGHT_UNTIL) return "stars";
    if (mood === "worried" || harness === "error") return "rain";
    if (mood === "relieved" || mood === "proud") return "warm";
    if (mood === "caring") return "fog";
    if (harness && FLOW_STATES.includes(harness)) return "gentle";
    return "clear";
}

export interface Particle {
    x: number;
    y: number;
    size: number;
    color: string;
    age: number;
    life: number;
}

const between = ([low, high]: readonly [number, number], random: () => number) => low + (high - low) * random();

export function spawn(profile: Profile, width: number, height: number, random = Math.random): Particle {
    const spread = Math.min(profile.spread, width / 2);
    return {
        x: width / 2 + between([-spread, spread], random),
        y: between([height * 0.05, height * 0.65], random),
        size: between(profile.size, random),
        color: profile.colors[Math.floor(random() * profile.colors.length) % profile.colors.length]!,
        age: 0,
        life: between(profile.life, random),
    };
}

/** Faint: at most 160/255, fading in over the first fifth of its life and out over the last 30%. */
export function alphaAt(particle: Particle): number {
    const t = particle.age / particle.life;
    const fade = t < 0.2 ? t / 0.2 : t > 0.7 ? Math.max(0, (1 - t) / 0.3) : 1;
    return (160 / 255) * fade;
}
