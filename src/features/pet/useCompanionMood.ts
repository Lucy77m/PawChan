// pattern: Imperative Shell
import { useEffect, useState } from "react";
import { commands, events } from "@/lib/generated/ipc";
import { createEventSubscriptions } from "@/lib/event-subscriptions";

export type CompanionMood = NonNullable<Awaited<ReturnType<typeof commands.getCompanionMood>>>;

/** The current mood with its reason. Rust decides when it starts and ends. */
export function useCompanionMood(): CompanionMood | null {
    const [mood, setMood] = useState<CompanionMood | null>(null);
    useEffect(() => {
        const subscriptions = createEventSubscriptions();
        let active = true;
        let updated = false;
        void subscriptions.listen(events.companionMoodUpdated.listen, ({ payload }) => {
            updated = true;
            if (active) setMood(payload ?? null);
        });
        void commands.getCompanionMood()
            .then(current => { if (active && !updated) setMood(current ?? null); })
            .catch(() => {});
        return () => {
            active = false;
            subscriptions.dispose();
        };
    }, []);
    return mood;
}
