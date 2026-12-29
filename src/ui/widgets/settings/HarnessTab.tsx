// pattern: Imperative Shell
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { CheckCircle2, Loader2, PlugZap, RefreshCw, ShieldCheck, TriangleAlert, Unplug } from "lucide-react";
import { clsx } from "clsx";
import {
    commands,
    type HarnessIntegrationOutcome,
    type HarnessIntegrationStatus,
    type HarnessKind,
} from "@/lib/generated/ipc";
import { getKokoroErrorMessage } from "@/lib/kokoro-bridge";
import { sectionHeadingClasses } from "@/ui/styles/settings-primitives";

const CORE_HARNESSES: HarnessKind[] = [
    "claude-code",
    "codex",
    "antigravity",
    "deepseek-harness",
];

const KIND_LABEL_KEYS: Record<string, string> = {
    "claude-code": "settings.harness.kinds.claude_code",
    "codex": "settings.harness.kinds.codex",
    "antigravity": "settings.harness.kinds.antigravity",
    "deepseek-harness": "settings.harness.kinds.deepseek_harness",
};

function kindLabelKey(kind: HarnessKind): string {
    return KIND_LABEL_KEYS[kind] ?? kind;
}

export default function HarnessTab() {
    const { t } = useTranslation();
    const [statuses, setStatuses] = useState<HarnessIntegrationStatus[]>([]);
    const [loading, setLoading] = useState(true);
    const [busy, setBusy] = useState<HarnessKind | "refresh" | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [outcome, setOutcome] = useState<HarnessIntegrationOutcome | null>(null);
    const [guardEnabled, setGuardEnabled] = useState(false);
    const [guardTools, setGuardTools] = useState("run_command");
    const [guardBusy, setGuardBusy] = useState(false);
    const [guardSaved, setGuardSaved] = useState(false);

    const applyStatuses = useCallback((next: HarnessIntegrationStatus[]) => {
        setStatuses(next);
        const antigravity = next.find(status => status.harness === "antigravity");
        if (antigravity?.antigravity_approval) {
            setGuardEnabled(Boolean(antigravity.antigravity_approval.approval_guard_enabled));
            const tools = antigravity.antigravity_approval.approval_tools;
            setGuardTools(Array.isArray(tools) ? tools.join(", ") : "run_command");
        }
    }, []);

    const refresh = useCallback(async () => {
        setBusy("refresh");
        setError(null);
        try {
            const next = await commands.getHarnessIntegrations();
            applyStatuses(Array.isArray(next) ? next : []);
        } catch (reason) {
            setError(getKokoroErrorMessage(reason));
        } finally {
            setLoading(false);
            setBusy(null);
        }
    }, [applyStatuses]);

    useEffect(() => {
        void refresh();
    }, [refresh]);

    const run = useCallback(async (harness: HarnessKind, action: "install" | "uninstall") => {
        setBusy(harness);
        setError(null);
        setOutcome(null);
        try {
            const result = action === "install"
                ? await commands.installHarnessIntegration(harness)
                : await commands.uninstallHarnessIntegration(harness);
            setOutcome(result);
            await refresh();
        } catch (reason) {
            setError(getKokoroErrorMessage(reason));
        } finally {
            setBusy(null);
        }
    }, [refresh]);

    const saveGuard = useCallback(async () => {
        setGuardBusy(true);
        setError(null);
        setGuardSaved(false);
        try {
            const tools = guardTools
                .split(/[,;\n]/)
                .map(tool => tool.trim())
                .filter(Boolean);
            const policy = await commands.setAntigravityApprovalGuard(guardEnabled, tools);
            setGuardEnabled(Boolean(policy?.approval_guard_enabled));
            setGuardTools(Array.isArray(policy?.approval_tools) ? policy.approval_tools.join(", ") : guardTools);
            setGuardSaved(true);
            await refresh();
        } catch (reason) {
            setError(getKokoroErrorMessage(reason));
        } finally {
            setGuardBusy(false);
        }
    }, [guardEnabled, guardTools, refresh]);

    const list = statuses.length > 0
        ? statuses
        : CORE_HARNESSES.map(harness => ({ harness } as HarnessIntegrationStatus));

    return (
        <div className="settings-stack space-y-5 text-[var(--color-text-primary)]">
            <header className="space-y-2">
                <div className="flex items-center justify-between gap-3">
                    <h3 className={sectionHeadingClasses}>{t("settings.harness.title")}</h3>
                    <button
                        type="button"
                        onClick={() => void refresh()}
                        disabled={busy !== null}
                        className="inline-flex items-center gap-1.5 rounded-md border border-[var(--color-border)] px-3 py-1.5 text-xs text-[var(--color-text-secondary)] transition-colors hover:border-[var(--color-border-accent)] hover:text-[var(--color-accent)] disabled:opacity-50"
                    >
                        <RefreshCw size={13} className={clsx(busy === "refresh" && "animate-spin")} />
                        {t("settings.harness.refresh")}
                    </button>
                </div>
                <p className="text-sm leading-relaxed text-[var(--color-text-secondary)]">
                    {t("settings.harness.description")}
                </p>
            </header>

            {loading && (
                <div className="flex items-center gap-2 text-sm text-[var(--color-text-muted)]">
                    <Loader2 size={15} className="animate-spin" />
                    {t("settings.harness.loading")}
                </div>
            )}

            {error && (
                <div role="alert" className="flex items-start gap-2 rounded-lg border border-red-400/40 bg-red-500/10 px-3 py-2 text-sm text-red-300">
                    <TriangleAlert size={16} className="mt-0.5 shrink-0" />
                    <span className="break-words">{error}</span>
                </div>
            )}

            {outcome && (
                <div role="status" aria-live="polite" className="flex items-start gap-2 rounded-lg border border-emerald-400/40 bg-emerald-500/10 px-3 py-2 text-sm text-emerald-300">
                    <CheckCircle2 size={16} className="mt-0.5 shrink-0" />
                    <div className="space-y-0.5 break-all">
                        <div>
                            {outcome.installed
                                ? t("settings.harness.notice.installed", { name: t(kindLabelKey(outcome.harness)) })
                                : t("settings.harness.notice.uninstalled", { name: t(kindLabelKey(outcome.harness)) })}
                        </div>
                        {outcome.backup_path && (
                            <div className="text-xs text-emerald-200/80">
                                {t("settings.harness.notice.backup", { path: outcome.backup_path })}
                            </div>
                        )}
                    </div>
                </div>
            )}

            <div className="space-y-3">
                {list.map((status) => {
                    const { harness } = status;
                    const installed = Boolean(status.installed);
                    const hasConfig = Boolean(status.config_exists);
                    const working = busy === harness;
                    const name = t(kindLabelKey(harness));
                    const isPlugin = status.mode === "plugin";
                    return (
                        <section
                            key={harness}
                            className="rounded-xl border border-[var(--color-border)] bg-black/20 px-4 py-3.5"
                        >
                            <div className="flex flex-wrap items-start justify-between gap-3">
                                <div className="min-w-0 space-y-1.5">
                                    <div className="flex items-center gap-2">
                                        <PlugZap size={16} className="shrink-0 text-[var(--color-accent)]" />
                                        <span className="font-medium">{name}</span>
                                        {status.mode && (
                                            <span className="rounded-full border border-[var(--color-border)] px-2 py-0.5 text-[11px] text-[var(--color-text-muted)]">
                                                {isPlugin ? t("settings.harness.mode.plugin") : t("settings.harness.mode.hooks")}
                                            </span>
                                        )}
                                        {status.mode && (
                                            <span
                                                className={clsx(
                                                    "inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px]",
                                                    installed
                                                        ? "bg-emerald-500/15 text-emerald-300"
                                                        : "bg-slate-500/20 text-[var(--color-text-muted)]",
                                                )}
                                            >
                                                {installed && <ShieldCheck size={12} />}
                                                {installed ? t("settings.harness.status.connected") : t("settings.harness.status.disconnected")}
                                            </span>
                                        )}
                                    </div>
                                    {status.config_path && (
                                        <div
                                            className="truncate font-mono text-xs text-[var(--color-text-muted)]"
                                            title={status.config_path}
                                        >
                                            {status.config_path}
                                        </div>
                                    )}
                                    {status.events && status.events.length > 0 && (
                                        <div className="flex flex-wrap gap-1">
                                            {status.events.map(event => (
                                                <span
                                                    key={event}
                                                    className="rounded bg-white/5 px-1.5 py-0.5 font-mono text-[10px] text-[var(--color-text-muted)]"
                                                >
                                                    {event}
                                                </span>
                                            ))}
                                        </div>
                                    )}
                                    {status.backup_count > 0 && (
                                        <div className="text-[11px] text-[var(--color-text-muted)]">
                                            {t("settings.harness.backups", { count: status.backup_count })}
                                        </div>
                                    )}
                                </div>
                                <div className="flex shrink-0 items-center gap-2">
                                    <button
                                        type="button"
                                        disabled={busy !== null}
                                        onClick={() => void run(harness, "install")}
                                        className="inline-flex items-center gap-1.5 rounded-md border border-[var(--color-border-accent)] bg-[var(--color-accent)]/10 px-3 py-1.5 text-xs font-medium text-[var(--color-accent)] transition-colors hover:bg-[var(--color-accent)]/20 disabled:opacity-50"
                                    >
                                        {working ? <Loader2 size={13} className="animate-spin" /> : <PlugZap size={13} />}
                                        {installed ? t("settings.harness.action.reinstall") : t("settings.harness.action.install")}
                                    </button>
                                    {(installed || (hasConfig && !isPlugin)) && (
                                        <button
                                            type="button"
                                            disabled={busy !== null}
                                            onClick={() => void run(harness, "uninstall")}
                                            className="inline-flex items-center gap-1.5 rounded-md border border-[var(--color-border)] px-3 py-1.5 text-xs text-[var(--color-text-secondary)] transition-colors hover:border-red-400/50 hover:text-red-300 disabled:opacity-50"
                                        >
                                            {working ? <Loader2 size={13} className="animate-spin" /> : <Unplug size={13} />}
                                            {t("settings.harness.action.uninstall")}
                                        </button>
                                    )}
                                </div>
                            </div>
                            {status.warning && (
                                <div
                                    role="note"
                                    className="mt-3 flex items-start gap-2 rounded-lg border border-amber-400/40 bg-amber-500/10 px-3 py-2 text-xs leading-relaxed text-amber-200"
                                >
                                    <TriangleAlert size={14} className="mt-0.5 shrink-0" />
                                    <span className="break-words">{status.warning}</span>
                                </div>
                            )}
                            {harness === "antigravity" && status.antigravity_approval && (
                                <div className="mt-3 space-y-2.5 border-t border-[var(--color-border)] pt-3">
                                    <div className="text-xs font-medium text-[var(--color-text-secondary)]">
                                        {t("settings.harness.antigravity.guardTitle")}
                                    </div>
                                    <p className="text-[11px] leading-relaxed text-[var(--color-text-muted)]">
                                        {t("settings.harness.antigravity.guardDescription")}
                                    </p>
                                    <label className="flex items-center gap-2 text-xs text-[var(--color-text-secondary)]">
                                        <input
                                            type="checkbox"
                                            checked={guardEnabled}
                                            disabled={guardBusy || busy !== null}
                                            onChange={event => setGuardEnabled(event.target.checked)}
                                            aria-label={t("settings.harness.antigravity.guardEnabled")}
                                            className="h-3.5 w-3.5 accent-[var(--color-accent)]"
                                        />
                                        <span>{t("settings.harness.antigravity.guardEnabled")}</span>
                                    </label>
                                    <label className="flex flex-wrap items-center gap-2 text-xs text-[var(--color-text-secondary)]">
                                        <span>{t("settings.harness.antigravity.guardToolsLabel")}</span>
                                        <input
                                            type="text"
                                            value={guardTools}
                                            disabled={guardBusy || busy !== null}
                                            onChange={event => setGuardTools(event.target.value)}
                                            placeholder={t("settings.harness.antigravity.guardToolsPlaceholder")}
                                            aria-label={t("settings.harness.antigravity.guardToolsLabel")}
                                            className="min-w-[10rem] flex-1 rounded-md border border-[var(--color-border)] bg-black/20 px-2 py-1 font-mono text-[11px] text-[var(--color-text-primary)] outline-none focus:border-[var(--color-border-accent)] disabled:opacity-50"
                                        />
                                    </label>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <button
                                            type="button"
                                            disabled={guardBusy || busy !== null}
                                            onClick={() => void saveGuard()}
                                            className="inline-flex items-center gap-1.5 rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px] text-[var(--color-text-secondary)] transition-colors hover:border-[var(--color-border-accent)] hover:text-[var(--color-accent)] disabled:opacity-50"
                                        >
                                            {guardBusy ? <Loader2 size={12} className="animate-spin" /> : <ShieldCheck size={12} />}
                                            {t("settings.harness.antigravity.guardSave")}
                                        </button>
                                        {guardSaved && (
                                            <span role="status" className="text-[11px] text-emerald-300">
                                                {t("settings.harness.antigravity.guardSaved")}
                                            </span>
                                        )}
                                    </div>
                                    <p className="text-[11px] leading-relaxed text-[var(--color-text-muted)]">
                                        {guardEnabled
                                            ? t("settings.harness.antigravity.guardEnabledHint")
                                            : t("settings.harness.antigravity.guardDisabledHint")}
                                    </p>
                                </div>
                            )}
                        </section>
                    );
                })}
            </div>

            <p className="text-xs leading-relaxed text-[var(--color-text-muted)]">
                {t("settings.harness.footnote")}
            </p>
        </div>
    );
}
