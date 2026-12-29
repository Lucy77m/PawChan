// pattern: Imperative Shell
import { useEffect, useState } from "react";
import { commands, events } from "@/lib/generated/ipc";
import { createEventSubscriptions } from "@/lib/event-subscriptions";
import { isQuotaSnapshot, type QuotaSnapshot } from "./quota";

export function useHarnessQuota(): QuotaSnapshot[] {
    const [quotas, setQuotas] = useState<QuotaSnapshot[]>([]);

    useEffect(() => {
        const subscriptions = createEventSubscriptions();
        let disposed = false;
        let revision = 0;

        void subscriptions.listen(events.harnessQuotaUpdated.listen, ({ payload }) => {
            if (disposed || !Array.isArray(payload)) return;
            revision++;
            setQuotas(payload.filter(isQuotaSnapshot));
        });
        void commands.getHarnessQuota()
            .then((initial) => {
                if (disposed || revision > 0 || !Array.isArray(initial)) return;
                setQuotas(initial.filter(isQuotaSnapshot));
            })
            .catch(() => {});

        return () => {
            disposed = true;
            subscriptions.dispose();
        };
    }, []);

    return quotas;
}
