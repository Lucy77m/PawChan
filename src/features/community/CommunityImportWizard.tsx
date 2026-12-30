// pattern: Imperative Shell
//! Community AI-companion compliance import wizard.
//!
//! Three entry tabs feed one mandatory two-step confirmation flow: preview
//! the original author/license terms first, then explicitly accept them
//! before anything is imported into the local library or character catalog.
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Check,
  ExternalLink,
  FileUp,
  FolderUp,
  Link2,
  Loader2,
  ShieldCheck,
  Sparkles,
  X,
} from "lucide-react";
import {
  cancelCommunityImport,
  confirmCommunityImport,
  getKokoroErrorMessage,
  previewCommunityImport,
  type CommunityImportPreview,
  type CommunityImportResult,
} from "@/lib/kokoro-bridge";
import { localizeLicenseNote } from "./attribution";
import catalog from "./community-catalog.json";

type WizardTab = "local" | "url" | "catalog";

type CatalogEntry = {
  readonly id: string;
  readonly name: string;
  readonly subtitle: string;
  readonly author: string;
  readonly source_url: string;
  readonly license: string;
  readonly format_hint: string;
  readonly access: string;
  readonly harness_matchers: readonly string[];
  readonly note: string;
};

type FileDropHandlers = {
  readonly onHover: (hovering: boolean) => void;
  readonly onDrop: (path: string) => void;
};

export type CommunityImportWizardDependencies = {
  readonly preview: (source: string) => Promise<CommunityImportPreview>;
  readonly confirm: (request: {
    staged_token: string;
    license_accepted: boolean;
    character_name?: string | null;
    harness_matchers?: string[] | null;
    activate?: boolean | null;
  }) => Promise<CommunityImportResult>;
  readonly cancel: (stagedToken: string) => Promise<void>;
  readonly pickFile: () => Promise<string | null>;
  readonly pickFolder: () => Promise<string | null>;
  readonly openExternalUrl: (url: string) => Promise<void>;
  readonly listenFileDrop: (handlers: FileDropHandlers) => Promise<() => void>;
};

export type CommunityImportWizardProps = {
  readonly open: boolean;
  readonly onClose: () => void;
  readonly onImported: (result: CommunityImportResult) => void | Promise<void>;
  readonly dependencies?: Partial<CommunityImportWizardDependencies>;
  /** A local path or URL to preview as soon as the wizard opens. */
  readonly initialSource?: string;
};

async function defaultPickFile(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    filters: [{ name: "AI Companion (.vrm / .zip)", extensions: ["vrm", "zip"] }],
  });
  return typeof selected === "string" ? selected : null;
}

async function defaultPickFolder(): Promise<string | null> {
  const selected = await open({ multiple: false, directory: true });
  return typeof selected === "string" ? selected : null;
}

/** Tauri consumes file drops before the page sees them, so only its own event carries the path. */
async function defaultListenFileDrop({ onHover, onDrop }: FileDropHandlers): Promise<() => void> {
  return getCurrentWebview().onDragDropEvent(({ payload }) => {
    onHover(payload.type === "enter" || payload.type === "over");
    if (payload.type === "drop" && payload.paths[0]) onDrop(payload.paths[0]);
  });
}

async function defaultOpenExternalUrl(url: string): Promise<void> {
  try {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  } catch (error) {
    console.warn("[CommunityImportWizard] Failed to open external URL", error);
  }
}

function normalizeMatcher(value: string): string {
  return value.trim();
}

export default function CommunityImportWizard({
  open: isOpen,
  onClose,
  onImported,
  dependencies,
  initialSource,
}: CommunityImportWizardProps) {
  const { t } = useTranslation();
  const id = useId();
  const deps = useMemo<CommunityImportWizardDependencies>(() => ({
    preview: dependencies?.preview ?? previewCommunityImport,
    confirm: dependencies?.confirm ?? confirmCommunityImport,
    cancel: dependencies?.cancel ?? cancelCommunityImport,
    pickFile: dependencies?.pickFile ?? defaultPickFile,
    pickFolder: dependencies?.pickFolder ?? defaultPickFolder,
    openExternalUrl: dependencies?.openExternalUrl ?? defaultOpenExternalUrl,
    listenFileDrop: dependencies?.listenFileDrop ?? defaultListenFileDrop,
  }), [dependencies]);

  const [tab, setTab] = useState<WizardTab>("local");
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [preview, setPreview] = useState<CommunityImportPreview | null>(null);
  const [name, setName] = useState("");
  const [matchers, setMatchers] = useState<string[]>([]);
  const [matcherInput, setMatcherInput] = useState("");
  const [accepted, setAccepted] = useState(false);
  const [importing, setImporting] = useState(false);
  const stagedTokenRef = useRef<string | null>(null);
  const [dropping, setDropping] = useState(false);
  const previewDropRef = useRef<((path: string) => void) | null>(null);

  const reset = useCallback(() => {
    const token = stagedTokenRef.current;
    stagedTokenRef.current = null;
    if (token) void deps.cancel(token).catch(() => undefined);
    setTab("local");
    setUrl("");
    setBusy(false);
    setImporting(false);
    setError(null);
    setPreview(null);
    setName("");
    setMatchers([]);
    setMatcherInput("");
    setAccepted(false);
  }, [deps]);

  useEffect(() => {
    if (!isOpen) reset();
  }, [isOpen, reset]);

  const acceptsDrop = isOpen && tab === "local" && !preview;
  useEffect(() => {
    if (!acceptsDrop) return;
    let disposed = false;
    const listening = deps.listenFileDrop({
      onHover: hovering => { if (!disposed) setDropping(hovering); },
      onDrop: path => { if (!disposed) previewDropRef.current?.(path); },
    });
    listening.catch(error => console.warn("[CommunityImportWizard] File drop unavailable", error));
    return () => {
      disposed = true;
      setDropping(false);
      void listening.then(stop => stop()).catch(() => undefined);
    };
  }, [acceptsDrop, deps]);

  const openedSource = useRef<string | undefined>(undefined);
  useEffect(() => {
    if (!isOpen) openedSource.current = undefined;
    else if (initialSource && openedSource.current !== initialSource) {
      openedSource.current = initialSource;
      previewDropRef.current?.(initialSource);
    }
  }, [isOpen, initialSource]);

  if (!isOpen) return null;

  // Both fields carry the same sentence when the license restricts the work.
  const licenseNotes = preview
    ? [...new Set([preview.commercial_note, preview.redistribution_note])].filter((note): note is string => !!note)
    : [];

  const discardPreview = () => {
    const token = stagedTokenRef.current;
    stagedTokenRef.current = null;
    if (token) void deps.cancel(token).catch(() => undefined);
    setPreview(null);
    setName("");
    setMatchers([]);
    setMatcherInput("");
    setAccepted(false);
    setError(null);
  };

  const close = () => {
    reset();
    onClose();
  };

  const runPreview = async (source: string) => {
    const trimmed = source.trim();
    if (!trimmed || busy) return;
    setBusy(true);
    setError(null);
    try {
      const result = await deps.preview(trimmed);
      stagedTokenRef.current = result.staged_token;
      setPreview(result);
      setName(result.name);
      setMatchers(Array.from(new Set(result.suggested_harness_matchers)));
      setAccepted(false);
    } catch (reason) {
      setError(getKokoroErrorMessage(reason));
    } finally {
      setBusy(false);
    }
  };

  previewDropRef.current = path => { if (!busy) void runPreview(path); };

  const pickLocal = async (pick: () => Promise<string | null>) => {
    if (busy) return;
    setError(null);
    try {
      const path = await pick();
      if (path) await runPreview(path);
    } catch (reason) {
      setError(getKokoroErrorMessage(reason));
    }
  };

  const addMatcher = () => {
    const next = normalizeMatcher(matcherInput);
    if (!next) return;
    setMatchers(current => current.includes(next) ? current : [...current, next]);
    setMatcherInput("");
  };

  const confirmImport = async () => {
    if (!preview || !accepted || importing) return;
    const finalName = name.trim();
    if (!finalName) return;
    setImporting(true);
    setError(null);
    try {
      const result = await deps.confirm({
        staged_token: preview.staged_token,
        license_accepted: true,
        character_name: finalName,
        harness_matchers: matchers,
      });
      stagedTokenRef.current = null;
      await onImported(result);
      reset();
      onClose();
    } catch (reason) {
      setError(getKokoroErrorMessage(reason));
    } finally {
      setImporting(false);
    }
  };

  const entries = catalog.entries as readonly CatalogEntry[];
  const tabs: ReadonlyArray<{ id: WizardTab; label: string; icon: React.ReactNode }> = [
    { id: "local", label: t("communityImport.tabs.local", { defaultValue: "Local .vrm / .zip" }), icon: <FileUp size={14} /> },
    { id: "url", label: t("communityImport.tabs.url", { defaultValue: "GitHub / HTTPS link" }), icon: <Link2 size={14} /> },
    { id: "catalog", label: t("communityImport.tabs.catalog", { defaultValue: "Community directory" }), icon: <Sparkles size={14} /> },
  ];

  return (
    <div className="fixed inset-0 z-[165] flex items-center justify-center bg-black/55 p-4" role="presentation">
      <section
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        data-community-import-wizard
        className="flex max-h-[90dvh] w-full max-w-[640px] flex-col overflow-hidden rounded-3xl border border-[var(--color-border-accent)]/60 bg-[var(--color-bg-elevated)] text-sm text-[var(--color-text-primary)] shadow-2xl backdrop-blur-2xl"
      >
        <header className="flex items-start justify-between gap-4 border-b border-[var(--color-border)] px-5 py-4">
          <div className="flex items-start gap-3">
            <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-2xl bg-[var(--color-accent)]/15 text-[var(--color-accent)]">
              <ShieldCheck size={18} aria-hidden="true" />
            </span>
            <div>
              <h2 id={`${id}-title`} className="text-base font-semibold">
                {t("communityImport.title", { defaultValue: "Import a community AI companion" })}
              </h2>
              <p className="mt-1 text-xs leading-5 text-[var(--color-text-secondary)]">
                {t("communityImport.subtitle", {
                  defaultValue: "PawChan never bundles community models. Every import shows the original author, license and source, and requires your explicit confirmation.",
                })}
              </p>
            </div>
          </div>
          <button
            type="button"
            data-community-close
            onClick={close}
            aria-label={t("common.actions.close", { defaultValue: "Close" })}
            className="rounded-lg p-1.5 text-[var(--color-text-muted)] transition hover:bg-white/5 hover:text-[var(--color-text-primary)]"
          >
            <X size={16} aria-hidden="true" />
          </button>
        </header>

        {!preview ? (
          <>
            <nav className="flex gap-1 border-b border-[var(--color-border)] px-4 py-2" aria-label={t("communityImport.tabs.label", { defaultValue: "Import source" })}>
              {tabs.map(item => (
                <button
                  key={item.id}
                  type="button"
                  data-community-tab={item.id}
                  onClick={() => { setTab(item.id); setError(null); }}
                  className={`inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-semibold transition ${
                    tab === item.id
                      ? "bg-[var(--color-accent)]/15 text-[var(--color-accent)]"
                      : "text-[var(--color-text-secondary)] hover:bg-white/5"
                  }`}
                >
                  {item.icon}
                  {item.label}
                </button>
              ))}
            </nav>
            <div className="space-y-4 overflow-y-auto px-5 py-4">
              {tab === "local" && (
                <div
                  data-community-dropzone
                  data-dropping={dropping || undefined}
                  className={`flex flex-col items-center gap-3 rounded-2xl border border-dashed px-4 py-8 text-center transition ${
                    dropping
                      ? "border-[var(--color-accent)] bg-[var(--color-accent)]/10"
                      : "border-[var(--color-border-accent)]/60 bg-black/15"
                  }`}
                >
                  <FolderUp size={28} className="text-[var(--color-accent)]" aria-hidden="true" />
                  <div>
                    <p className="font-semibold">
                      {t("communityImport.local.drop_title", { defaultValue: "Drop a .vrm model or character .zip here" })}
                    </p>
                    <p className="mt-1 text-xs leading-5 text-[var(--color-text-muted)]">
                      {t("communityImport.local.drop_desc", {
                        defaultValue: "Nothing is installed before you review the author, license and restrictions.",
                      })}
                    </p>
                  </div>
                  <button
                    type="button"
                    data-community-pick-file
                    disabled={busy}
                    onClick={() => void pickLocal(deps.pickFile)}
                    className="inline-flex items-center gap-2 rounded-xl border border-[var(--color-border)] px-4 py-2 text-xs font-semibold text-[var(--color-text-secondary)] transition hover:border-[var(--color-accent)] hover:text-[var(--color-accent)] disabled:opacity-50"
                  >
                    {busy ? <Loader2 size={14} className="animate-spin" /> : <FileUp size={14} />}
                    {t("communityImport.local.choose", { defaultValue: "Choose file…" })}
                  </button>
                  <button
                    type="button"
                    data-community-pick-folder
                    disabled={busy}
                    onClick={() => void pickLocal(deps.pickFolder)}
                    className="text-xs text-[var(--color-text-muted)] underline-offset-2 transition hover:text-[var(--color-accent)] hover:underline disabled:opacity-50"
                  >
                    {t("communityImport.local.choose_folder", { defaultValue: "Choose LangCore folder…" })}
                  </button>
                </div>
              )}

              {tab === "url" && (
                <div className="space-y-2">
                  <label htmlFor={`${id}-url`} className="block text-xs font-semibold text-[var(--color-text-secondary)]">
                    {t("communityImport.url.label", { defaultValue: "Public GitHub Release or HTTPS link" })}
                  </label>
                  <div className="flex gap-2">
                    <input
                      id={`${id}-url`}
                      data-community-url
                      value={url}
                      onChange={event => setUrl(event.target.value)}
                      onKeyDown={event => { if (event.key === "Enter") void runPreview(url); }}
                      placeholder="https://github.com/owner/repo/releases/download/v1/model.vrm"
                      className="min-w-0 flex-1 rounded-xl border border-[var(--color-border)] bg-black/20 px-3 py-2 text-xs text-[var(--color-text-primary)] outline-none focus:border-[var(--color-border-accent)]"
                    />
                    <button
                      type="button"
                      data-community-preview
                      disabled={busy || url.trim().length === 0}
                      onClick={() => void runPreview(url)}
                      className="inline-flex items-center gap-1.5 rounded-xl bg-[var(--color-accent)] px-4 py-2 text-xs font-semibold text-black transition hover:brightness-110 disabled:opacity-50"
                    >
                      {busy ? <Loader2 size={13} className="animate-spin" /> : <Sparkles size={13} />}
                      {t("communityImport.url.preview", { defaultValue: "Preview" })}
                    </button>
                  </div>
                  <p className="text-[11px] leading-5 text-[var(--color-text-muted)]">
                    {t("communityImport.url.hint", {
                      defaultValue: "Only HTTPS links are accepted. GitHub Release downloads may follow one hop to GitHub's signed asset hosts.",
                    })}
                  </p>
                </div>
              )}

              {tab === "catalog" && (
                <div className="space-y-3">
                  <p data-community-catalog-notice className="rounded-xl border border-[var(--color-border)] bg-black/15 px-3 py-2 text-[11px] leading-5 text-[var(--color-text-secondary)]">
                    {t("communityImport.catalog.notice", {
                      defaultValue: "Directory links open the original creator's page. Download the model there under its own license, then bring the .vrm or .zip back to the Local tab to import.",
                    })}
                  </p>
                  <div className="space-y-2">
                    {entries.map(entry => (
                      <article
                        key={entry.id}
                        data-community-catalog-id={entry.id}
                        className="rounded-2xl border border-[var(--color-border)] bg-black/15 p-3"
                      >
                        <div className="flex items-start justify-between gap-3">
                          <div className="min-w-0">
                            <h3 className="truncate text-sm font-semibold">{entry.name}</h3>
                            <p className="truncate text-[11px] text-[var(--color-text-muted)]">{entry.subtitle}</p>
                          </div>
                          <span className="shrink-0 rounded-full border border-[var(--color-border-accent)]/50 px-2 py-0.5 text-[10px] text-[var(--color-accent)]">
                            {entry.license}
                          </span>
                        </div>
                        <p className="mt-2 text-[11px] leading-5 text-[var(--color-text-secondary)]">
                          {t("communityImport.catalog.author", { defaultValue: "Author" })}: {entry.author}
                        </p>
                        <p className="mt-1 text-[11px] leading-5 text-[var(--color-text-muted)]">{entry.note}</p>
                        <div className="mt-2 flex flex-wrap items-center gap-2">
                          <button
                            type="button"
                            data-community-open-link={entry.id}
                            onClick={() => void deps.openExternalUrl(entry.source_url)}
                            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--color-border)] px-2.5 py-1 text-[11px] text-[var(--color-text-secondary)] transition hover:border-[var(--color-accent)] hover:text-[var(--color-accent)]"
                          >
                            <ExternalLink size={12} />
                            {t("communityImport.catalog.open", { defaultValue: "Open creator page" })}
                          </button>
                          <button
                            type="button"
                            data-community-use-local
                            onClick={() => setTab("local")}
                            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--color-border)] px-2.5 py-1 text-[11px] text-[var(--color-text-secondary)] transition hover:border-[var(--color-accent)] hover:text-[var(--color-accent)]"
                          >
                            <FolderUp size={12} />
                            {t("communityImport.catalog.back_to_local", { defaultValue: "I downloaded it — open Local tab" })}
                          </button>
                          {entry.harness_matchers.length > 0 && (
                            <span className="text-[10px] text-[var(--color-text-muted)]">
                              {entry.harness_matchers.join(" · ")}
                            </span>
                          )}
                        </div>
                      </article>
                    ))}
                  </div>
                </div>
              )}

              {busy && tab !== "local" && (
                <p role="status" className="flex items-center gap-2 text-xs text-[var(--color-text-muted)]">
                  <Loader2 size={13} className="animate-spin" />
                  {t("communityImport.loading", { defaultValue: "Fetching metadata…" })}
                </p>
              )}
              {error && (
                <p role="alert" className="flex items-start gap-2 rounded-xl border border-red-300/30 bg-red-400/10 px-3 py-2 text-xs leading-5 text-red-300">
                  <AlertTriangle size={14} className="mt-0.5 shrink-0" />
                  <span className="break-words">{error}</span>
                </p>
              )}
            </div>
          </>
        ) : (
          <div className="space-y-4 overflow-y-auto px-5 py-4" data-community-preview-step>
            <div className="rounded-2xl border border-[var(--color-border)] bg-black/15 p-4">
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <h3 className="text-base font-semibold" data-community-preview-name>{preview.name}</h3>
                  <p className="mt-1 text-[11px] text-[var(--color-text-muted)]">
                    {preview.format === "vrm" ? "VRM" : preview.format === "langcore"
                      ? t("communityImport.preview.langcore_package", { defaultValue: "LangCore 2D character" })
                      : t("communityImport.preview.character_package", { defaultValue: "Character package (.zip)" })}
                  </p>
                </div>
                <span className="shrink-0 rounded-full border border-[var(--color-border-accent)]/50 px-2.5 py-1 text-[10px] text-[var(--color-accent)]">
                  {preview.format}
                </span>
              </div>
              <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1.5 text-xs">
                <dt className="text-[var(--color-text-muted)]">{t("communityImport.preview.author", { defaultValue: "Original author" })}</dt>
                <dd data-community-preview-author className="break-words font-medium">{localizeLicenseNote(preview.author, t)}</dd>
                <dt className="text-[var(--color-text-muted)]">{t("communityImport.preview.license", { defaultValue: "License" })}</dt>
                <dd data-community-preview-license className="break-words font-medium">
                  {localizeLicenseNote(preview.license, t)}
                  {preview.license_url && (
                    <button
                      type="button"
                      onClick={() => void deps.openExternalUrl(preview.license_url!)}
                      className="ml-2 inline-flex items-center gap-1 text-[var(--color-accent)] hover:underline"
                    >
                      <ExternalLink size={11} />
                      {t("communityImport.preview.license_link", { defaultValue: "License page" })}
                    </button>
                  )}
                </dd>
                <dt className="text-[var(--color-text-muted)]">{t("communityImport.preview.source", { defaultValue: "Source" })}</dt>
                <dd data-community-preview-source className="break-all text-[var(--color-text-secondary)]">
                  {preview.source_url ?? preview.source}
                </dd>
              </dl>
              {preview.license_text && (
                <div className="mt-3">
                  <p className="mb-1 text-[11px] font-semibold text-[var(--color-text-secondary)]">
                    {t("communityImport.preview.license_file", { defaultValue: "License file included in this pack" })}
                  </p>
                  <pre data-community-license-file tabIndex={0} className="max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-black/25 p-2 text-[10px] leading-4 text-[var(--color-text-secondary)]">{preview.license_text}</pre>
                </div>
              )}
              {licenseNotes.length > 0 && (
                <div data-community-preview-notes className="mt-3 space-y-1.5 rounded-xl border border-amber-300/30 bg-amber-400/10 px-3 py-2 text-[11px] leading-5 text-amber-200">
                  {licenseNotes.map(note => <p key={note}>{localizeLicenseNote(note, t)}</p>)}
                </div>
              )}
              <details className="mt-3 text-[11px] text-[var(--color-text-muted)]">
                <summary className="cursor-pointer select-none">{t("communityImport.preview.terms_summary", { defaultValue: "View license receipt summary" })}</summary>
                <pre className="mt-2 whitespace-pre-wrap break-words rounded-lg bg-black/25 p-2 text-[10px] leading-4">{preview.terms_text}</pre>
              </details>
            </div>

            <div className="space-y-3">
              <div>
                <label htmlFor={`${id}-name`} className="mb-1 block text-xs font-semibold text-[var(--color-text-secondary)]">
                  {t("communityImport.preview.character_name", { defaultValue: "Character name" })}
                </label>
                <input
                  id={`${id}-name`}
                  data-community-name
                  value={name}
                  onChange={event => setName(event.target.value)}
                  maxLength={128}
                  className="w-full rounded-xl border border-[var(--color-border)] bg-black/20 px-3 py-2 text-xs outline-none focus:border-[var(--color-border-accent)]"
                />
              </div>
              <div>
                <label htmlFor={`${id}-matcher`} className="mb-1 block text-xs font-semibold text-[var(--color-text-secondary)]">
                  {t("communityImport.preview.harness_matchers", { defaultValue: "Auto-switch model matchers" })}
                </label>
                <div className="flex flex-wrap gap-1.5" data-community-matchers>
                  {matchers.map(matcher => (
                    <span key={matcher} className="inline-flex items-center gap-1 rounded-full bg-[var(--color-accent)]/15 px-2.5 py-1 text-[11px] text-[var(--color-accent)]">
                      {matcher}
                      <button
                        type="button"
                        data-community-remove-matcher={matcher}
                        aria-label={`${t("common.actions.remove", { defaultValue: "Remove" })} ${matcher}`}
                        onClick={() => setMatchers(current => current.filter(item => item !== matcher))}
                        className="rounded-full p-0.5 hover:bg-black/20"
                      >
                        <X size={11} />
                      </button>
                    </span>
                  ))}
                </div>
                <div className="mt-2 flex gap-2">
                  <input
                    id={`${id}-matcher`}
                    data-community-matcher-input
                    value={matcherInput}
                    onChange={event => setMatcherInput(event.target.value)}
                    onKeyDown={event => {
                      if (event.key !== "Enter") return;
                      event.preventDefault();
                      addMatcher();
                    }}
                    placeholder={t("communityImport.preview.matcher_placeholder", { defaultValue: "e.g. deepseek*" })}
                    className="min-w-0 flex-1 rounded-xl border border-[var(--color-border)] bg-black/20 px-3 py-1.5 text-xs outline-none focus:border-[var(--color-border-accent)]"
                  />
                  <button
                    type="button"
                    data-community-add-matcher
                    onClick={addMatcher}
                    className="rounded-xl border border-[var(--color-border)] px-3 py-1.5 text-xs text-[var(--color-text-secondary)] transition hover:border-[var(--color-accent)] hover:text-[var(--color-accent)]"
                  >
                    {t("communityImport.preview.add_matcher", { defaultValue: "Add" })}
                  </button>
                </div>
              </div>
              <label className="flex items-start gap-2 rounded-xl border border-[var(--color-border)] bg-black/15 px-3 py-2.5 text-xs leading-5 text-[var(--color-text-secondary)]">
                <input
                  type="checkbox"
                  data-community-accept-license
                  checked={accepted}
                  onChange={event => setAccepted(event.target.checked)}
                  className="mt-1 h-3.5 w-3.5 accent-[var(--color-accent)]"
                />
                <span>
                  {t("communityImport.preview.accept", {
                    defaultValue: "I have read the original author, license and redistribution notes above, and I agree to keep this attribution with the imported character.",
                    author: localizeLicenseNote(preview.author, t),
                    license: localizeLicenseNote(preview.license, t),
                  })}
                </span>
              </label>
            </div>

            {error && (
              <p role="alert" className="flex items-start gap-2 rounded-xl border border-red-300/30 bg-red-400/10 px-3 py-2 text-xs leading-5 text-red-300">
                <AlertTriangle size={14} className="mt-0.5 shrink-0" />
                <span className="break-words">{error}</span>
              </p>
            )}

            <div className="flex items-center justify-between gap-3 border-t border-[var(--color-border)] pt-3">
              <button
                type="button"
                data-community-back
                onClick={discardPreview}
                disabled={importing}
                className="rounded-xl border border-[var(--color-border)] px-4 py-2 text-xs font-semibold text-[var(--color-text-secondary)] transition hover:border-[var(--color-border-accent)] disabled:opacity-50"
              >
                {t("communityImport.preview.back", { defaultValue: "Back" })}
              </button>
              <button
                type="button"
                data-community-confirm
                onClick={() => void confirmImport()}
                disabled={!accepted || name.trim().length === 0 || importing}
                className="inline-flex items-center gap-2 rounded-xl bg-[var(--color-accent)] px-4 py-2 text-xs font-semibold text-black transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-50"
              >
                {importing ? <Loader2 size={13} className="animate-spin" /> : <Check size={13} />}
                {t("communityImport.preview.confirm", { defaultValue: "Import with attribution" })}
              </button>
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
