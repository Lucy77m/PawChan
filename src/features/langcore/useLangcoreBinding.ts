// pattern: Imperative Shell
import { useEffect, useState } from "react";
import { commands, events } from "@/lib/generated/ipc";

/** The LangCore model bound to a character, or null. `undefined` while unknown. */
export function useLangcoreBinding(characterId: string | null | undefined): string | null | undefined {
    const [binding, setBinding] = useState<{ characterId: string; modelId: string | null }>();

    useEffect(() => {
        if (!characterId) return;
        let disposed = false;
        let revision = 0;
        const read = () => {
            const current = ++revision;
            void commands.getLangcoreBinding(characterId)
                .then((modelId) => {
                    if (!disposed && current === revision) setBinding({ characterId, modelId: modelId ?? null });
                })
                .catch(() => {
                    if (!disposed && current === revision) setBinding({ characterId, modelId: null });
                });
        };
        read();
        const unlisten = events.langcoreBindingUpdated?.listen(({ payload }) => {
            if (!payload || payload === characterId) read();
        });
        unlisten?.catch(() => {});
        return () => {
            disposed = true;
            void unlisten?.then((stop) => stop()).catch(() => {});
        };
    }, [characterId]);

    if (!characterId) return null;
    return binding?.characterId === characterId ? binding.modelId : undefined;
}
