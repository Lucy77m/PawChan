// pattern: Imperative Shell
//! PawChan minimal first-run flow:
//! 1) welcome + language, 2) one-click local Harness connection (skippable),
//! 3) pick built-in Tsumugi or open the community AI-companion importer,
//! 4) launch desktop-pet mode immediately or continue to LLM setup.
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Check,
  ChevronRight,
  Cpu,
  Languages,
  Loader2,
  PawPrint,
  Rocket,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { Select } from "@/components/ui/select";

export type QuickStartLanguage = "en" | "zh" | "zh-TW" | "ja" | "ko" | "ru";

export type QuickStartCharacter = Readonly<{
  id: string;
  name: string;
  description: string;
  avatarPath: string | null;
}>;

export type QuickStartHarnessStatus = Readonly<{
  harness: string;
  installed: boolean;
  available?: boolean;
}>;

export type PawChanQuickStartProps = Readonly<{
  characters: ReadonlyArray<QuickStartCharacter>;
  draftCharacterId: string | null;
  initialLanguage: QuickStartLanguage;
  characterError?: string | null;
  onLanguageSelect: (language: QuickStartLanguage) => void;
  onCharacterSelect: (characterId: string) => void | Promise<void>;
  onDetectHarness?: () => Promise<ReadonlyArray<QuickStartHarnessStatus>>;
  onInstallHarness?: (harness: string) => Promise<void>;
  onOpenCommunityImport?: () => void;
  onStartPetMode: () => void | Promise<void>;
  onContinueLlmSetup: () => void;
  onDismiss: () => void;
}>;

type Stage = "welcome" | "harness" | "character" | "ready";

const LANGUAGE_OPTIONS: ReadonlyArray<{ code: QuickStartLanguage; label: string }> = [
  { code: "en", label: "English" },
  { code: "zh", label: "简体中文" },
  { code: "zh-TW", label: "繁體中文" },
  { code: "ja", label: "日本語" },
  { code: "ko", label: "한국어" },
  { code: "ru", label: "Русский" },
];

const HARNESS_LABEL_KEYS: Readonly<Record<string, string>> = {
  "claude-code": "settings.harness.kinds.claude_code",
  codex: "settings.harness.kinds.codex",
  antigravity: "settings.harness.kinds.antigravity",
  "deepseek-harness": "settings.harness.kinds.deepseek_harness",
};

function initials(name: string): string {
  return Array.from(name.trim()).slice(0, 2).join("").toUpperCase() || "?";
}

function preferredBuiltIn(characters: ReadonlyArray<QuickStartCharacter>): QuickStartCharacter | undefined {
  const deepseek = characters.find(character => /deepseek/i.test(character.name) || /deepseek/i.test(character.id));
  if (deepseek) return deepseek;
  return characters.find(character => character.id === "tsumugi" || /tsumugi|つむぎ/i.test(character.name))
    ?? characters[0];
}

export default function PawChanQuickStart(props: PawChanQuickStartProps) {
  const { t } = useTranslation();
  const [stage, setStage] = useState<Stage>("welcome");
  const [language, setLanguage] = useState<QuickStartLanguage>(props.initialLanguage);
  const [harnesses, setHarnesses] = useState<ReadonlyArray<QuickStartHarnessStatus>>([]);
  const [detecting, setDetecting] = useState(false);
  const [installing, setInstalling] = useState<string | "all" | null>(null);
  const [harnessMessage, setHarnessMessage] = useState<string | null>(null);
  const [selectingId, setSelectingId] = useState<string | null>(null);
  const [starting, setStarting] = useState(false);

  useEffect(() => {
    window.dispatchEvent(new Event("kokoro:welcome-wave"));
  }, []);

  const detectHarness = async () => {
    if (!props.onDetectHarness) {
      setHarnesses([]);
      return;
    }
    setDetecting(true);
    setHarnessMessage(null);
    try {
      const result = await props.onDetectHarness();
      setHarnesses(result);
    } catch {
      setHarnessMessage(t("pawchanQuickStart.harness.detect_failed", {
        defaultValue: "Could not inspect local Harness configs. You can skip this step and connect later in Settings → Harness.",
      }));
    } finally {
      setDetecting(false);
    }
  };

  useEffect(() => {
    if (stage !== "harness") return;
    void detectHarness();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [stage]);

  const pendingHarnesses = useMemo(
    () => harnesses.filter(item => !item.installed && item.available !== false),
    [harnesses],
  );

  const installOne = async (harness: string) => {
    if (!props.onInstallHarness || installing) return;
    setInstalling(harness);
    setHarnessMessage(null);
    try {
      await props.onInstallHarness(harness);
      await detectHarness();
    } catch {
      setHarnessMessage(t("pawchanQuickStart.harness.install_failed", {
        defaultValue: "Could not update that Harness integration. Check the status and retry in Settings → Harness.",
      }));
    } finally {
      setInstalling(null);
    }
  };

  const installAll = async () => {
    if (!props.onInstallHarness || installing || pendingHarnesses.length === 0) return;
    setInstalling("all");
    setHarnessMessage(null);
    try {
      for (const item of pendingHarnesses) {
        await props.onInstallHarness(item.harness);
      }
      await detectHarness();
    } catch {
      setHarnessMessage(t("pawchanQuickStart.harness.install_failed", {
        defaultValue: "Could not update that Harness integration. Check the status and retry in Settings → Harness.",
      }));
    } finally {
      setInstalling(null);
    }
  };

  const selectCharacter = async (characterId: string) => {
    if (selectingId) return;
    setSelectingId(characterId);
    try {
      await props.onCharacterSelect(characterId);
    } catch {
      // The overlay owns the localized activation error and retry state.
    } finally {
      setSelectingId(null);
    }
  };

  const enterReady = async () => {
    if (!props.draftCharacterId) {
      const preferred = preferredBuiltIn(props.characters);
      if (preferred) await selectCharacter(preferred.id);
    }
    setStage("ready");
  };

  const startPetMode = async () => {
    if (starting) return;
    setStarting(true);
    try {
      await props.onStartPetMode();
    } finally {
      setStarting(false);
    }
  };

  const primary = "w-full rounded-xl bg-[var(--color-accent)] px-4 py-3 text-sm font-semibold text-black transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-50";
  const secondary = "w-full rounded-xl border border-[var(--color-border)] px-4 py-2.5 text-sm text-[var(--color-text-secondary)] transition hover:border-[var(--color-accent)] hover:text-[var(--color-accent)] disabled:opacity-50";

  const stageIndex = ["welcome", "harness", "character", "ready"].indexOf(stage) + 1;

  return (
    <div
      data-quick-start
      data-quick-start-stage={stage}
      className="pointer-events-none fixed inset-0 z-[140] flex items-end p-4 md:items-center md:pl-[4vw]"
    >
      <section className="pointer-events-auto max-h-[88dvh] w-full overflow-y-auto rounded-3xl border border-[var(--color-border)] bg-[var(--color-bg-elevated)] p-6 text-sm text-[var(--color-text-primary)] shadow-2xl md:w-[34vw] md:max-w-md">
        <div className="flex items-center justify-between gap-2 text-xs text-[var(--color-text-secondary)]">
          <span className="flex items-center gap-2"><PawPrint size={15} aria-hidden="true" />PawChan</span>
          <div className="flex items-center gap-2">
            <span className="text-[10px] uppercase tracking-[0.18em] text-[var(--color-text-muted)]">{stageIndex}/4</span>
            <label className="flex min-w-0 items-center gap-1">
              <Languages size={14} aria-hidden="true" />
              <Select
                ariaLabel={t("onboarding.intro.language", { defaultValue: "Choose language" })}
                value={language}
                className="min-w-32"
                onChange={value => {
                  const next = value as QuickStartLanguage;
                  setLanguage(next);
                  props.onLanguageSelect(next);
                }}
                options={LANGUAGE_OPTIONS.map(({ code, label }) => ({ value: code, label }))}
              />
            </label>
          </div>
        </div>

        {stage === "welcome" && (
          <div className="my-6 space-y-3" data-quick-start-panel="welcome">
            <h2 className="text-xl font-semibold">
              {t("pawchanQuickStart.welcome.title", { defaultValue: "Meet PawChan, your multi-Harness AI companion" })}
            </h2>
            <p className="leading-relaxed text-[var(--color-text-secondary)]">
              {t("pawchanQuickStart.welcome.description", {
                defaultValue: "PawChan stays on your desktop while Claude Code, Codex, Antigravity or DeepSeek Harness work. Set it up in three quick steps — you can bring your own LLM later.",
              })}
            </p>
            <ul className="space-y-1.5 text-xs text-[var(--color-text-muted)]">
              <li className="flex items-center gap-2"><Check size={13} className="text-[var(--color-accent)]" />{t("pawchanQuickStart.welcome.bullet_harness", { defaultValue: "One-click local Harness connection" })}</li>
              <li className="flex items-center gap-2"><Check size={13} className="text-[var(--color-accent)]" />{t("pawchanQuickStart.welcome.bullet_character", { defaultValue: "Built-in Tsumugi or a community AI companion with author credit" })}</li>
              <li className="flex items-center gap-2"><Check size={13} className="text-[var(--color-accent)]" />{t("pawchanQuickStart.welcome.bullet_pet", { defaultValue: "Desktop-pet mode works before configuring an LLM" })}</li>
            </ul>
            <button
              type="button"
              data-quick-start-next="harness"
              onClick={() => { props.onLanguageSelect(language); setStage("harness"); }}
              className={primary}
            >
              {t("pawchanQuickStart.welcome.start", { defaultValue: "Get started" })}
            </button>
          </div>
        )}

        {stage === "harness" && (
          <div className="my-6 space-y-4" data-quick-start-panel="harness">
            <div>
              <h2 className="flex items-center gap-2 text-lg font-semibold">
                <Cpu size={17} className="text-[var(--color-accent)]" aria-hidden="true" />
                {t("pawchanQuickStart.harness.title", { defaultValue: "Connect your local Harness" })}
              </h2>
              <p className="mt-1 text-xs leading-5 text-[var(--color-text-secondary)]">
                {t("pawchanQuickStart.harness.description", {
                  defaultValue: "PawChan can detect installed coding agents and add its hook integration to their own config files. You can skip and configure this later.",
                })}
              </p>
            </div>
            {detecting ? (
              <p role="status" className="flex items-center gap-2 text-xs text-[var(--color-text-muted)]">
                <Loader2 size={13} className="animate-spin" />
                {t("pawchanQuickStart.harness.detecting", { defaultValue: "Detecting local Harness configs…" })}
              </p>
            ) : harnesses.length > 0 ? (
              <ul className="space-y-2" data-quick-start-harness-list>
                {harnesses.map(item => (
                  <li key={item.harness} className="flex items-center justify-between gap-2 rounded-xl border border-[var(--color-border)] bg-black/15 px-3 py-2">
                    <div className="min-w-0">
                      <p className="truncate text-xs font-semibold">
                        {t(HARNESS_LABEL_KEYS[item.harness] ?? item.harness, { defaultValue: item.harness })}
                      </p>
                      <p className="text-[10px] text-[var(--color-text-muted)]">
                        {item.installed
                          ? t("pawchanQuickStart.harness.installed", { defaultValue: "Connected" })
                          : item.available === false
                            ? t("pawchanQuickStart.harness.unavailable", { defaultValue: "Not detected on this machine" })
                            : t("pawchanQuickStart.harness.ready", { defaultValue: "Ready to connect" })}
                      </p>
                    </div>
                    {item.installed ? (
                      <Check size={15} className="shrink-0 text-emerald-400" aria-hidden="true" />
                    ) : (
                      <button
                        type="button"
                        data-quick-start-install-harness={item.harness}
                        disabled={installing !== null || item.available === false || !props.onInstallHarness}
                        onClick={() => void installOne(item.harness)}
                        className="shrink-0 rounded-lg border border-[var(--color-border)] px-2.5 py-1 text-[11px] text-[var(--color-text-secondary)] transition hover:border-[var(--color-accent)] hover:text-[var(--color-accent)] disabled:opacity-50"
                      >
                        {installing === item.harness
                          ? <Loader2 size={12} className="animate-spin" />
                          : t("pawchanQuickStart.harness.connect", { defaultValue: "Connect" })}
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="rounded-xl border border-[var(--color-border)] bg-black/15 px-3 py-2 text-xs text-[var(--color-text-muted)]">
                {t("pawchanQuickStart.harness.empty", { defaultValue: "No Harness integrations were detected yet. You can connect them anytime in Settings → Harness." })}
              </p>
            )}
            {harnessMessage && (
              <p role="alert" className="rounded-xl border border-amber-300/30 bg-amber-400/10 px-3 py-2 text-xs leading-5 text-amber-200">{harnessMessage}</p>
            )}
            <div className="space-y-2">
              {pendingHarnesses.length > 0 && (
                <button
                  type="button"
                  data-quick-start-install-all
                  disabled={installing !== null || !props.onInstallHarness}
                  onClick={() => void installAll()}
                  className={primary}
                >
                  {installing === "all"
                    ? <span className="inline-flex items-center gap-2"><Loader2 size={14} className="animate-spin" />{t("pawchanQuickStart.harness.connecting", { defaultValue: "Connecting…" })}</span>
                    : t("pawchanQuickStart.harness.connect_all", { defaultValue: "Connect all detected Harness" })}
                </button>
              )}
              <button
                type="button"
                data-quick-start-next="character"
                disabled={installing !== null}
                onClick={() => setStage("character")}
                className={pendingHarnesses.length > 0 ? secondary : primary}
              >
                {t("pawchanQuickStart.harness.skip_or_next", {
                  defaultValue: pendingHarnesses.length > 0 ? "Skip for now" : "Continue",
                })}
              </button>
            </div>
          </div>
        )}

        {stage === "character" && (
          <div className="my-6 space-y-4" data-quick-start-panel="character">
            <div>
              <h2 className="flex items-center gap-2 text-lg font-semibold">
                <Sparkles size={17} className="text-[var(--color-accent)]" aria-hidden="true" />
                {t("pawchanQuickStart.character.title", { defaultValue: "Choose your AI companion" })}
              </h2>
              <p className="mt-1 text-xs leading-5 text-[var(--color-text-secondary)]">
                {t("pawchanQuickStart.character.description", {
                  defaultValue: "Start with the built-in Tsumugi VRM, or bring a community AI companion under its original author's license.",
                })}
              </p>
            </div>
            <div className="grid gap-2 sm:grid-cols-2">
              {props.characters.map(character => (
                <button
                  key={character.id}
                  type="button"
                  data-quick-start-character-id={character.id}
                  onClick={() => void selectCharacter(character.id)}
                  disabled={selectingId !== null}
                  className={`flex items-center gap-3 rounded-2xl border p-3 text-left transition ${props.draftCharacterId === character.id ? "border-[var(--color-accent)] bg-[var(--color-accent)]/12" : "border-[var(--color-border)] bg-black/15 hover:border-[var(--color-border-accent)]"}`}
                >
                  <span className="grid h-11 w-11 shrink-0 place-items-center overflow-hidden rounded-xl border border-[var(--color-border)] bg-[var(--color-accent)]/10 text-xs font-bold text-[var(--color-accent)]">
                    {character.avatarPath ? <img src={character.avatarPath} alt="" className="h-full w-full object-cover" /> : initials(character.name)}
                  </span>
                  <span className="min-w-0">
                    <span className="block truncate text-sm font-semibold">{character.name}</span>
                    <span className="mt-1 line-clamp-2 block text-xs leading-4 text-[var(--color-text-muted)]">{character.description}</span>
                  </span>
                </button>
              ))}
            </div>
            {props.characterError && (
              <p role="alert" className="rounded-xl border border-red-300/30 bg-red-400/10 px-3 py-2 text-xs leading-5 text-red-300">
                {props.characterError}
              </p>
            )}
            <button
              type="button"
              data-quick-start-open-import
              onClick={() => props.onOpenCommunityImport?.()}
              className="flex w-full items-center justify-between gap-2 rounded-2xl border border-dashed border-[var(--color-border-accent)]/60 bg-black/15 px-4 py-3 text-left text-xs text-[var(--color-text-secondary)] transition hover:border-[var(--color-accent)] hover:text-[var(--color-accent)]"
            >
              <span className="flex items-center gap-2">
                <ShieldCheck size={15} aria-hidden="true" />
                {t("pawchanQuickStart.character.open_import", { defaultValue: "Import a community AI companion (with author credit)" })}
              </span>
              <ChevronRight size={14} aria-hidden="true" />
            </button>
            <div className="flex gap-2">
              <button
                type="button"
                data-quick-start-back="harness"
                onClick={() => setStage("harness")}
                className="rounded-xl border border-[var(--color-border)] px-4 py-2.5 text-xs text-[var(--color-text-secondary)] transition hover:border-[var(--color-border-accent)]"
              >
                {t("pawchanQuickStart.back", { defaultValue: "Back" })}
              </button>
              <button
                type="button"
                data-quick-start-next="ready"
                disabled={selectingId !== null}
                onClick={() => void enterReady()}
                className={primary}
              >
                {t("pawchanQuickStart.character.next", { defaultValue: "Continue" })}
              </button>
            </div>
          </div>
        )}

        {stage === "ready" && (
          <div className="my-6 space-y-4" data-quick-start-panel="ready">
            <div>
              <h2 className="flex items-center gap-2 text-lg font-semibold">
                <Rocket size={17} className="text-[var(--color-accent)]" aria-hidden="true" />
                {t("pawchanQuickStart.ready.title", { defaultValue: "You are ready to go" })}
              </h2>
              <p className="mt-1 text-xs leading-5 text-[var(--color-text-secondary)]">
                {t("pawchanQuickStart.ready.description", {
                  defaultValue: "Desktop-pet mode shows your companion right away. You can configure an LLM at any time later for full conversations.",
                })}
              </p>
            </div>
            <button
              type="button"
              data-quick-start-start-pet
              disabled={starting}
              onClick={() => void startPetMode()}
              className={primary}
            >
              {starting
                ? <span className="inline-flex items-center gap-2"><Loader2 size={14} className="animate-spin" />{t("pawchanQuickStart.ready.starting", { defaultValue: "Starting…" })}</span>
                : t("pawchanQuickStart.ready.start_pet", { defaultValue: "Launch desktop-pet mode (configure LLM later)" })}
            </button>
            <button
              type="button"
              data-quick-start-continue-llm
              onClick={() => props.onContinueLlmSetup()}
              className={secondary}
            >
              {t("pawchanQuickStart.ready.continue_llm", { defaultValue: "Continue to LLM conversation setup" })}
            </button>
            <div className="flex justify-between text-xs">
              <button type="button" data-quick-start-back="character" onClick={() => setStage("character")} className="py-1 text-[var(--color-text-secondary)] hover:underline">
                {t("pawchanQuickStart.back", { defaultValue: "Back" })}
              </button>
              <button type="button" data-onboarding-action="dismiss" onClick={props.onDismiss} className="py-1 text-[var(--color-text-secondary)] hover:underline">
                {t("onboarding.intro.later", { defaultValue: "Set up later" })}
              </button>
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
