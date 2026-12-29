// pattern: Imperative Shell
import { useEffect, useState } from "react";
import { commands, events } from "@/lib/generated/ipc";
import { createEventSubscriptions } from "@/lib/event-subscriptions";
import { isHarnessSnapshot, type HarnessSnapshot } from "./harness-state";

export function useHarnessState(): HarnessSnapshot | null {
    const [snapshot, setSnapshot] = useState<HarnessSnapshot | null>(null);

    useEffect(() => {
        const subscriptions = createEventSubscriptions();
        let disposed = false;
        let revision = 0;

        void subscriptions.listen(events.harnessStateUpdated.listen, ({ payload }) => {
            if (disposed || !isHarnessSnapshot(payload)) return;
            revision++;
            setSnapshot(payload);
        });
        void commands.getHarnessState()
            .then((initial) => {
                if (disposed || revision > 0 || !isHarnessSnapshot(initial)) return;
                setSnapshot(initial);
            })
            .catch(() => {});

        return () => {
            disposed = true;
            subscriptions.dispose();
        };
    }, []);

    return snapshot;
}
