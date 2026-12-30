// pattern: Imperative Shell
import { useEffect, useRef, useState } from "react";
import type { HarnessState, MoodKind } from "@/lib/generated/ipc";
import { PROFILES, alphaAt, pickWeather, spawn, type Particle, type Shape, type Weather } from "./weather";

/** The clock only matters around midnight. */
const CLOCK_MS = 5 * 60_000;
const FRAME_MS = 1000 / 20;

function draw(context: CanvasRenderingContext2D, shape: Shape, particle: Particle) {
    const { x, y, size } = particle;
    context.globalAlpha = alphaAt(particle);
    context.fillStyle = context.strokeStyle = particle.color;
    context.lineWidth = 1.2;
    context.beginPath();
    if (shape === "line") {
        context.moveTo(x, y);
        context.lineTo(x + size * 0.18, y + size);
        context.stroke();
        return;
    }
    if (shape === "star") {
        for (let point = 0; point < 8; point++) {
            const radius = point % 2 === 0 ? size : size * 0.4;
            const angle = (point * Math.PI) / 4;
            context.lineTo(x + radius * Math.cos(angle), y + radius * Math.sin(angle));
        }
        context.fill();
        return;
    }
    context.arc(x, y, size, 0, Math.PI * 2);
    if (shape === "ring") context.stroke();
    else context.fill();
}

/** A click-through particle layer over the pet. Nothing runs when the sky is clear. */
export default function WeatherLayer({
    mood,
    harness,
    paused,
}: {
    mood: MoodKind | null;
    harness: HarnessState | null;
    paused: boolean;
}) {
    const canvasRef = useRef<HTMLCanvasElement>(null);
    const [now, setNow] = useState(() => new Date());
    useEffect(() => {
        const timer = window.setInterval(() => setNow(new Date()), CLOCK_MS);
        return () => window.clearInterval(timer);
    }, []);

    const weather: Weather = pickWeather(now, mood, harness);
    const still = typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const running = weather !== "clear" && !paused && !still;

    useEffect(() => {
        const canvas = canvasRef.current;
        if (!running || !canvas) return;
        const context = canvas.getContext("2d");
        if (!context) return;
        // `running` already excludes a clear sky.
        const profile = PROFILES[weather as Exclude<Weather, "clear">];
        const fresh = () => spawn(profile, canvas.width, canvas.height);
        canvas.width = window.innerWidth;
        canvas.height = window.innerHeight;
        const [low, high] = profile.count;
        const particles = Array.from({ length: low + Math.floor(Math.random() * (high - low + 1)) }, () => {
            const particle = fresh();
            particle.age = Math.random() * particle.life;
            return particle;
        });
        const step = () => {
            if (canvas.width !== window.innerWidth || canvas.height !== window.innerHeight) {
                canvas.width = window.innerWidth;
                canvas.height = window.innerHeight;
            }
            context.clearRect(0, 0, canvas.width, canvas.height);
            particles.forEach((particle, index) => {
                particle.age += FRAME_MS / 1000;
                particle.x += (profile.drift[0] * FRAME_MS) / 1000;
                particle.y += (profile.drift[1] * FRAME_MS) / 1000;
                if (particle.age >= particle.life) particles[index] = fresh();
                else draw(context, profile.shape, particle);
            });
        };
        const timer = window.setInterval(step, FRAME_MS);
        return () => {
            window.clearInterval(timer);
            context.clearRect(0, 0, canvas.width, canvas.height);
        };
    }, [running, weather]);

    if (!running) return null;
    return (
        <canvas ref={canvasRef} data-memory-weather={weather} aria-hidden="true"
            style={{ position: "absolute", inset: 0, pointerEvents: "none", zIndex: 5 }} />
    );
}
