// pattern: Imperative Shell
import { useTranslation } from "react-i18next";
import type { HarnessState } from "@/lib/generated/ipc";
import type { CompanionMood } from "@/features/pet/useCompanionMood";
import { harnessKindLabel, harnessStateKey, type HarnessSnapshot } from "./harness-state";

type Tone = "busy" | "good" | "ask" | "bad" | "calm";

const STATE_TONES: Record<HarnessState, Tone> = {
    idle: "calm",
    thinking: "busy",
    reading: "busy",
    coding: "busy",
    running_tool: "busy",
    subagent_juggle: "busy",
    compacting: "calm",
    waiting_approval: "ask",
    done: "good",
    error: "bad",
};

const MOOD_TONES: Record<CompanionMood["kind"], Tone> = {
    worried: "bad", relieved: "good", proud: "good", caring: "ask",
};

/** One short label at rest. Hovering the pet opens the details and the reason for its mood. */
export default function HarnessStatusPill({ snapshot, mood = null, expanded = false }: {
    snapshot: HarnessSnapshot | null;
    mood?: CompanionMood | null;
    expanded?: boolean;
}) {
    const { t } = useTranslation();
    const working = snapshot && snapshot.state !== "idle" ? snapshot : null;
    if (!working && !mood) return null;
    const moodLabel = mood && t(`petStatus.mood.${mood.kind}`);
    const reason = mood && t(`petStatus.mood.${mood.kind}_why`, {
        harness: harnessKindLabel(mood.harness),
        count: mood.kind === "worried" || mood.kind === "relieved" ? mood.errors : mood.minutes,
    });
    const summary = working?.summary.trim();
    return (
        <div data-harness-state={working?.state ?? "idle"} data-mood={mood?.kind} data-expanded={expanded}
            data-tone={working ? STATE_TONES[working.state] : mood ? MOOD_TONES[mood.kind] : "calm"}
            className="paw-surface paw-pill">
            <div className="paw-pill-line">
                <i />
                <span>
                    {working
                        ? [expanded && harnessKindLabel(working.harness), t(harnessStateKey(working.state))].filter(Boolean).join(" · ")
                        : moodLabel}
                    {working && working.active_subagents > 0 && ` ×${working.active_subagents}`}
                </span>
            </div>
            {expanded && summary && <p>{summary}</p>}
            {expanded && reason && <p>{working ? `${moodLabel} · ${reason}` : reason}</p>}
        </div>
    );
}
