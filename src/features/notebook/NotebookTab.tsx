// pattern: Imperative Shell
import "./notebook.css";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { ChevronLeft, ChevronRight, FolderOpen, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import {
    applyCompanionHomeChanges, discardCompanionHomeEdits, getCompanionHome, getKokoroErrorMessage,
    getNotebook, getNotebookNote, openCompanionHome, saveNotebookNote, setCompanionHomeConfig,
    type CompanionHomeConfig, type CompanionHomeStatus, type HomeChange, type NotebookDay, type NotebookView,
} from "@/lib/kokoro-bridge";
import type { HarnessKind } from "@/lib/generated/ipc";
import { harnessKindLabel } from "@/features/harness/harness-state";
import { inputClasses, sectionHeadingClasses } from "@/ui/styles/settings-primitives";
import { SettingsSwitchRow } from "@/ui/widgets/settings/SettingsSwitch";
import { useActionDialog } from "@/ui/widgets/ActionDialog";
import Bookshelf from "@/features/workshop/Bookshelf";
import { dayLevel, formatDate, monthCells, monthOf, shiftMonth, taskCount, weekdayNames } from "./notebook-core";

const buttonClasses = "inline-flex items-center gap-1.5 rounded-full border border-[var(--color-border)] px-3.5 py-1.5 text-sm text-[var(--color-text-secondary)] transition-colors hover:border-[var(--color-accent)] hover:text-[var(--color-accent)] disabled:opacity-50 disabled:pointer-events-none";

function Changes({ changes }: { changes: readonly HomeChange[] }) {
    const { t } = useTranslation();
    const row = (change: HomeChange): { title: string; before?: string; after?: string; conflict?: boolean } => {
        switch (change.kind) {
            case "add_memory": return { title: t("notebook.changes.add"), after: change.content, conflict: change.conflict };
            case "edit_memory": return { title: t("notebook.changes.edit"), before: change.before, after: change.after };
            case "move_memory": return { title: t(`notebook.changes.move_${change.tier}`), after: change.content };
            case "forget_memory": return { title: t("notebook.changes.forget"), before: change.content };
            case "edit_soul": return {
                title: t(`notebook.changes.soul_${change.field}`),
                before: change.before, after: change.after, conflict: change.conflict,
            };
        }
    };
    return (
        <ul className="notebook-changes">
            {changes.map((change, index) => {
                const { title, before, after, conflict } = row(change);
                return (
                    <li key={index}>
                        <strong>{title}</strong>
                        {before && <del>{before}</del>}
                        {after && <ins>{after}</ins>}
                        {conflict && <em>{t(change.kind === "edit_soul" ? "notebook.changes.conflict_soul" : "notebook.changes.conflict_memory")}</em>}
                    </li>
                );
            })}
        </ul>
    );
}

function DayFacts({ day }: { day: NotebookDay | undefined }) {
    const { t } = useTranslation();
    if (!day) return <p className="settings-description">{t("notebook.day.empty")}</p>;
    const facts = [
        day.chats > 0 && t("notebook.day.chats", { count: day.chats }),
        ...Object.entries(day.tasks).map(([harness, count]) =>
            t("notebook.day.tasks", { count: count ?? 0, harness: harnessKindLabel(harness as HarnessKind) })),
        day.work_minutes > 0 && t("notebook.day.work", { count: day.work_minutes }),
        day.errors > 0 && t("notebook.day.errors", { count: day.errors }),
        day.touches > 0 && t("notebook.day.touches", { count: day.touches }),
    ].filter((fact): fact is string => Boolean(fact));
    return <ul className="notebook-facts">{facts.map(fact => <li key={fact}>{fact}</li>)}</ul>;
}

function DayNote({ characterId, date, onError }: {
    characterId: string;
    date: string;
    onError: (message: string | null) => void;
}) {
    const { t } = useTranslation();
    const [saved, setSaved] = useState<string | null>(null);
    const [draft, setDraft] = useState("");
    const [busy, setBusy] = useState(false);

    useEffect(() => {
        let active = true;
        getNotebookNote(characterId, date).then(note => {
            if (!active) return;
            setSaved(note);
            setDraft(note);
        }).catch(error => { if (active) onError(getKokoroErrorMessage(error)); });
        return () => { active = false; };
    }, [characterId, date, onError]);

    async function save() {
        setBusy(true);
        onError(null);
        try {
            await saveNotebookNote(characterId, date, draft);
            setSaved(draft);
        } catch (error) {
            onError(getKokoroErrorMessage(error));
        } finally {
            setBusy(false);
        }
    }

    return (
        <div className="notebook-note">
            <textarea className={inputClasses} rows={4} maxLength={20000} value={draft} disabled={saved === null || busy}
                aria-label={t("notebook.note.label")} placeholder={t("notebook.note.placeholder")}
                onChange={event => setDraft(event.target.value)} />
            <button type="button" className={buttonClasses} disabled={saved === null || busy || draft === saved}
                onClick={() => void save()}>
                {t(saved !== null && saved !== "" && draft === saved ? "notebook.note.saved" : "notebook.note.save")}
            </button>
        </div>
    );
}

/** The page is long, so bring a new error to where the user is looking. */
const showAlert = (alert: HTMLElement | null) => alert?.scrollIntoView?.({ block: "nearest" });

/** "Our notebook": days together, notes, and the Markdown copy of memories. */
export default function NotebookTab({ characterId }: { characterId: string }) {
    const { t, i18n } = useTranslation();
    const language = i18n?.language || "en";
    const [home, setHome] = useState<CompanionHomeStatus | null>(null);
    const [view, setView] = useState<NotebookView | null>(null);
    const [month, setMonth] = useState<string | null>(null);
    const [selected, setSelected] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const [notice, setNotice] = useState<string | null>(null);
    const { ask, dialog } = useActionDialog();
    const request = useRef(0);

    const load = useCallback(async () => {
        const current = ++request.current;
        try {
            const [found, notebook] = await Promise.all([getCompanionHome(characterId), getNotebook(characterId)]);
            if (current !== request.current) return;
            let status = found;
            // The files are written in the language of the interface.
            const fileLanguage = language.startsWith("zh") ? "zh" : "en";
            if (status.config.language !== fileLanguage) {
                status = await setCompanionHomeConfig(characterId, { ...status.config, language: fileLanguage });
                if (current !== request.current) return;
            }
            setHome(status);
            setView(notebook);
            setMonth(shown => shown ?? monthOf(notebook.today));
            setSelected(shown => shown ?? notebook.today);
        } catch (reason) {
            if (current === request.current) setError(getKokoroErrorMessage(reason));
        }
    }, [characterId, language]);

    useEffect(() => {
        void load();
        return () => { request.current++; };
    }, [load]);

    async function run(action: () => Promise<string | null | void>) {
        setBusy(true);
        setError(null);
        setNotice(null);
        try {
            setNotice(await action() || null);
            await load();
        } catch (reason) {
            setError(getKokoroErrorMessage(reason));
        } finally {
            setBusy(false);
        }
    }

    const change = (patch: Partial<CompanionHomeConfig>) => run(async () => {
        if (home) await setCompanionHomeConfig(characterId, { ...home.config, ...patch });
    });

    const apply = () => run(async () => {
        if (!home) return;
        const result = await applyCompanionHomeChanges(characterId, home.fingerprint);
        if (result.failed.length > 0) throw new Error(result.failed.join("\n"));
        return t("notebook.mirror.applied", { count: result.applied });
    });

    async function discard() {
        const decision = await ask({
            title: t("notebook.mirror.discard"),
            description: t("notebook.mirror.discard_confirm"),
            confirmLabel: t("notebook.mirror.discard"),
            cancelLabel: t("common.actions.cancel"),
        });
        if (decision !== null) await run(async () => { await discardCompanionHomeEdits(characterId); });
    }

    if (!home || !view || !month || !selected) return (
        <div className="settings-stack">
            {error ? <p role="alert" className="text-sm text-red-300">{error}</p>
                : <p className="settings-description">{t("notebook.loading")}</p>}
        </div>
    );

    const { config } = home;
    const days = new Map(view.days.map(day => [day.date, day]));
    const { totals } = view;
    const damaged = home.soul === "damaged" || home.partner === "damaged";
    const stat = (label: string, value: ReactNode) => (
        <div className="notebook-stat"><dt>{label}</dt><dd>{value}</dd></div>
    );
    const longDate = (date: string) => formatDate(date, language, { year: "numeric", month: "long", day: "numeric" });

    return (
        <div className="settings-stack notebook">
            {dialog}
            <header>
                <h3 className={sectionHeadingClasses}>{t("notebook.title")}</h3>
                <p className="settings-description">{t("notebook.description")}</p>
            </header>
            {error && <p ref={showAlert} key={error} role="alert" className="notebook-error">{error}</p>}
            {notice && <p role="status" className="settings-description">{notice}</p>}

            <section className="settings-section">
                <dl className="notebook-stats">
                    {stat(t("notebook.totals.days"), totals.days)}
                    {stat(t("notebook.totals.chats"), totals.chats)}
                    {stat(t("notebook.totals.tasks"), totals.tasks)}
                    {stat(t("notebook.totals.hours"), Math.round(totals.work_minutes / 6) / 10)}
                    {stat(t("notebook.totals.touches"), totals.touches)}
                </dl>
                {totals.busiest_day && (
                    <p className="settings-description">
                        {t("notebook.totals.busiest", { date: longDate(totals.busiest_day.date), count: taskCount(totals.busiest_day) })}
                        {totals.favorite_harness && " " + t("notebook.totals.favorite", { harness: harnessKindLabel(totals.favorite_harness as HarnessKind) })}
                    </p>
                )}
            </section>

            <section className="settings-section notebook-days">
                <div>
                    <div className="notebook-month">
                        <button type="button" aria-label={t("notebook.calendar.previous")} onClick={() => setMonth(shiftMonth(month, -1))}><ChevronLeft size={16} /></button>
                        <span aria-live="polite">{formatDate(`${month}-01`, language, { year: "numeric", month: "long" })}</span>
                        <button type="button" aria-label={t("notebook.calendar.next")} disabled={month >= monthOf(view.today)}
                            onClick={() => setMonth(shiftMonth(month, 1))}><ChevronRight size={16} /></button>
                    </div>
                    <div className="notebook-calendar">
                        {weekdayNames(language).map((name, index) => <span key={index} aria-hidden="true">{name}</span>)}
                        {monthCells(month).map((date, index) => date
                            ? <button key={date} type="button" data-level={dayLevel(days.get(date))}
                                aria-pressed={date === selected} aria-label={longDate(date)}
                                aria-current={date === view.today ? "date" : undefined}
                                disabled={date > view.today} onClick={() => setSelected(date)}>{Number(date.slice(8))}</button>
                            : <i key={index} />)}
                    </div>
                </div>
                <div className="notebook-page">
                    <h4>{longDate(selected)}</h4>
                    <DayFacts day={days.get(selected)} />
                    <DayNote key={characterId + selected} characterId={characterId} date={selected} onError={setError} />
                </div>
            </section>

            {totals.milestones.length > 0 && (
                <section className="settings-section">
                    <h3>{t("notebook.milestones.title")}</h3>
                    <ul className="notebook-milestones">
                        {[...totals.milestones].reverse().slice(0, 8).map(milestone => (
                            <li key={milestone.kind + milestone.count}>
                                <span>{t(`notebook.milestones.${milestone.kind}`, { count: milestone.count })}</span>
                                <time dateTime={milestone.date}>{longDate(milestone.date)}</time>
                            </li>
                        ))}
                    </ul>
                </section>
            )}

            <Bookshelf />

            <section className="settings-section">
                <h3>{t("notebook.mirror.title")}</h3>
                <SettingsSwitchRow checked={config.mirror_enabled} disabled={busy} label={t("notebook.mirror.enable")}
                    description={t("notebook.mirror.enable_hint")}
                    onClick={() => void change({ mirror_enabled: !config.mirror_enabled })} />
                {config.mirror_enabled && <>
                    <p className="settings-description notebook-path">{home.folder}</p>
                    <div className="notebook-actions">
                        <button type="button" className={buttonClasses} disabled={busy}
                            onClick={() => void run(() => openCompanionHome(characterId))}>
                            <FolderOpen size={14} />{t("notebook.mirror.open")}
                        </button>
                        <button type="button" className={buttonClasses} disabled={busy} onClick={() => void run(async () => {})}>
                            <RefreshCw size={14} />{t("notebook.mirror.check")}
                        </button>
                    </div>
                    {damaged && <p role="alert" className="notebook-error">{t("notebook.mirror.damaged")}</p>}
                    {home.changes.length > 0 && <>
                        <p className="settings-caption">{t("notebook.mirror.pending", { count: home.changes.length })}</p>
                        <Changes changes={home.changes} />
                    </>}
                    {(damaged || home.changes.length > 0) && (
                        <div className="notebook-actions">
                            {home.changes.length > 0 && <button type="button" className={buttonClasses + " notebook-primary"} disabled={busy}
                                onClick={() => void apply()}>{t("notebook.mirror.apply")}</button>}
                            <button type="button" className={buttonClasses} disabled={busy}
                                onClick={() => void discard()}>{t("notebook.mirror.discard")}</button>
                        </div>
                    )}
                </>}
            </section>

            <section className="settings-section">
                <h3>{t("notebook.life.title")}</h3>
                <SettingsSwitchRow checked={config.journal_enabled} disabled={busy} label={t("notebook.life.journal")}
                    description={t("notebook.life.journal_hint")} onClick={() => void change({ journal_enabled: !config.journal_enabled })} />
                <SettingsSwitchRow checked={config.mood_enabled} disabled={busy} label={t("notebook.life.mood")}
                    description={t("notebook.life.mood_hint")} onClick={() => void change({ mood_enabled: !config.mood_enabled })} />
                <SettingsSwitchRow checked={config.welcome_back_enabled} disabled={busy} label={t("notebook.life.welcome")}
                    description={t("notebook.life.welcome_hint")} onClick={() => void change({ welcome_back_enabled: !config.welcome_back_enabled })} />
            </section>
        </div>
    );
}
