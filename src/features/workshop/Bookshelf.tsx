// pattern: Imperative Shell
import "./bookshelf.css";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, events, type WorkshopObject } from "@/lib/generated/ipc";
import { formatDate } from "@/features/notebook/notebook-core";
import { bookTitle, localDate, momentText, spineHue } from "./workshop-core";

const SHELVES = 2;
const PER_SHELF = 10;

/** What the companion kept: finished work, fed files and dreams. */
export default function Bookshelf() {
    const { t, i18n } = useTranslation();
    const [objects, setObjects] = useState<WorkshopObject[]>([]);
    const [selected, setSelected] = useState<string | null>(null);

    const read = useCallback(() => {
        void commands.listWorkshopObjects()
            .then((list) => { if (Array.isArray(list)) setObjects(list); })
            .catch(() => {});
    }, []);

    useEffect(() => {
        read();
        const unlisten = events.workshopUpdated?.listen(read);
        unlisten?.catch(() => {});
        return () => { void unlisten?.then((stop) => stop()).catch(() => {}); };
    }, [read]);

    const bySlot = new Map(objects.filter((entry) => entry.slot !== null).map((entry) => [entry.slot, entry]));
    const archived = objects.length - bySlot.size;
    const open = objects.find((entry) => entry.id === selected);
    const date = (seconds: number) => formatDate(localDate(seconds), i18n.resolvedLanguage ?? i18n.language,
        { year: "numeric", month: "long", day: "numeric" });

    return (
        <section className="settings-section" data-bookshelf>
            <h3>{t("workshop.title")}</h3>
            <p className="settings-description">{t("workshop.description")}</p>
            {objects.length === 0 ? <p className="settings-description">{t("workshop.empty")}</p> : (
                <div className="bookshelf">
                    {Array.from({ length: SHELVES }, (_, shelf) => (
                        <div key={shelf} className="bookshelf-row">
                            {Array.from({ length: PER_SHELF }, (_, index) => {
                                const slot = shelf * PER_SHELF + index;
                                const entry = bySlot.get(slot);
                                if (!entry) return <i key={slot} aria-hidden="true" />;
                                const title = bookTitle(entry, t);
                                return (
                                    <button key={entry.id} type="button" data-kind={entry.kind}
                                        aria-pressed={selected === entry.id} title={title}
                                        style={{ "--spine-hue": spineHue(entry) } as React.CSSProperties}
                                        onClick={() => setSelected(selected === entry.id ? null : entry.id)}>
                                        <span>{title}</span>
                                    </button>
                                );
                            })}
                        </div>
                    ))}
                </div>
            )}
            {archived > 0 && <p className="settings-caption">{t("workshop.archived", { count: archived })}</p>}
            {open && (
                <div className="bookshelf-page" data-bookshelf-page={open.id}>
                    <h4>{bookTitle(open, t)}</h4>
                    <ul>
                        <li>{t(`workshop.source.${open.source}`)} · {date(open.created_at)}</li>
                        {open.source === "harness" && (
                            <li>{t("workshop.work", { minutes: Math.max(1, Math.round((open.duration_secs ?? 0) / 60)), count: open.tool_count ?? 0 })}</li>
                        )}
                        {open.kind === "dream" && <li>{momentText({ kind: "dream", object: open }, t)}</li>}
                        {(open.revisit_count ?? 0) > 0 && <li>{t("workshop.revisited", { count: open.revisit_count ?? 0 })}</li>}
                    </ul>
                    <button type="button" data-action="remove" className="bookshelf-remove"
                        onClick={() => {
                            setSelected(null);
                            void commands.removeWorkshopObject(open.id).then(read).catch(() => {});
                        }}>
                        {t("workshop.remove")}
                    </button>
                </div>
            )}
        </section>
    );
}
