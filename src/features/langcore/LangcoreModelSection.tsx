// pattern: Imperative Shell
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Trash2 } from "lucide-react";
import { APP_SETTING_KEYS, readStringSetting } from "@/lib/app-settings";
import { commands, events, type LangcoreModelInfo } from "@/lib/generated/ipc";
import { getKokoroErrorMessage } from "@/lib/kokoro-bridge";
import { useActionDialog } from "@/ui/widgets/ActionDialog";
import { useLangcoreBinding } from "./useLangcoreBinding";

/** Local LangCore library and which model the active character shows. */
export default function LangcoreModelSection() {
    const { t } = useTranslation();
    const { ask, dialog } = useActionDialog();
    const characterId = readStringSetting(APP_SETTING_KEYS.activeCharacterId, "") || "default";
    const binding = useLangcoreBinding(characterId);
    const [models, setModels] = useState<LangcoreModelInfo[]>([]);
    const [error, setError] = useState<string | null>(null);
    const [unavailable, setUnavailable] = useState<string | null>(null);

    const refresh = useCallback(() => {
        void commands.listLangcoreModels()
            .then((list) => {
                setModels(Array.isArray(list) ? list : []);
                setUnavailable(null);
            })
            .catch((reason) => setUnavailable(getKokoroErrorMessage(reason)));
    }, []);

    useEffect(() => {
        refresh();
        const unlisten = events.langcoreBindingUpdated?.listen(refresh);
        unlisten?.catch(() => {});
        return () => { void unlisten?.then((stop) => stop()).catch(() => {}); };
    }, [refresh]);

    const run = (action: Promise<unknown>) => {
        setError(null);
        void action.then(refresh).catch((reason) => setError(getKokoroErrorMessage(reason)));
    };

    const remove = async (model: LangcoreModelInfo) => {
        const result = await ask({
            title: t("settings.model.langcore.delete"),
            description: t("settings.model.langcore.confirmDelete", { name: model.name }),
            confirmLabel: t("common.actions.delete"),
            cancelLabel: t("common.actions.cancel"),
            danger: true,
        });
        if (result !== null) run(commands.deleteLangcoreModel(model.id));
    };

    return (
        <section className="mt-4 space-y-2" data-langcore-models>
            {dialog}
            <h4 className="text-xs font-semibold text-[var(--color-text-secondary)]">{t("settings.model.langcore.title")}</h4>
            <p className="text-[11px] leading-5 text-[var(--color-text-muted)]">{t("settings.model.langcore.hint")}</p>
            {error && <p role="alert" className="break-words text-xs text-red-400">{error}</p>}
            {unavailable && <p className="break-words text-xs text-[var(--color-text-muted)]">{unavailable}</p>}
            {!unavailable && models.length === 0 && <p className="text-xs text-[var(--color-text-muted)]">{t("settings.model.langcore.empty")}</p>}
            {models.map((model) => {
                const active = binding === model.id;
                return (
                    <div key={model.id} data-langcore-model={model.id}
                        className="flex items-center gap-3 rounded-xl border border-[var(--color-border)] px-3 py-2 text-xs">
                        <div className="min-w-0 flex-1">
                            <div className="truncate text-sm font-medium">{model.name}</div>
                            <div className="truncate text-[11px] text-[var(--color-text-muted)]">
                                {[model.author, model.license, t("settings.model.langcore.parts", { count: model.part_count })]
                                    .filter(Boolean).join(" · ")}
                            </div>
                        </div>
                        {active && <span className="text-[var(--color-accent)]">{t("settings.model.langcore.using")}</span>}
                        <button type="button" data-action={active ? "stop" : "use"}
                            className="rounded-lg border border-[var(--color-border)] px-2.5 py-1 hover:border-[var(--color-accent)]"
                            onClick={() => run(commands.setLangcoreBinding(characterId, active ? null : model.id))}>
                            {t(active ? "settings.model.langcore.stop" : "settings.model.langcore.use")}
                        </button>
                        <button type="button" data-action="delete" aria-label={t("settings.model.langcore.delete")}
                            title={t("settings.model.langcore.delete")}
                            className="rounded-md p-1.5 text-[var(--color-text-muted)] hover:text-red-400"
                            onClick={() => void remove(model)}>
                            <Trash2 size={14} />
                        </button>
                    </div>
                );
            })}
        </section>
    );
}
