// pattern: Imperative Shell
import { useEffect, useState } from "react";
import { clsx } from "clsx";
import { useTranslation } from "react-i18next";
import { listAcpAgents, type AcpAgentInfo, type LlmProviderConfig } from "@/lib/kokoro-bridge";
import { inputClasses, labelClasses } from "../../styles/settings-primitives";

const CUSTOM = "custom";

function extraString(provider: LlmProviderConfig, key: string): string {
  const value = provider.extra?.[key];
  return typeof value === "string" ? value : "";
}

/** Choose which local coding agent speaks for the companion. */
export function AcpAgentSettings({ provider, onChange }: {
  provider: LlmProviderConfig;
  onChange: (updates: Partial<LlmProviderConfig>) => void;
}) {
  const { t } = useTranslation();
  const [agents, setAgents] = useState<AcpAgentInfo[]>([]);
  const [failed, setFailed] = useState(false);
  const selected = extraString(provider, "acp_agent") || "claude";

  useEffect(() => {
    let active = true;
    listAcpAgents()
      .then(found => { if (active) setAgents(Array.isArray(found) ? found : []); })
      .catch(() => { if (active) setFailed(true); });
    return () => { active = false; };
  }, []);

  // Models belong to one agent, so a different agent starts with its default.
  function chooseAgent(agent: string) {
    if (agent === selected) return;
    const extra: LlmProviderConfig["extra"] = { ...provider.extra, acp_agent: agent };
    delete extra.acp_command;
    delete extra.acp_args;
    onChange({ extra, model: undefined });
  }

  function setExtra(key: string, value: string) {
    const extra: LlmProviderConfig["extra"] = { ...provider.extra, acp_agent: selected };
    if (value) extra[key] = value;
    else delete extra[key];
    onChange({ extra });
  }

  const current = agents.find(agent => agent.agent === selected);
  return (
    <div className="space-y-3">
      <div>
        <div className={labelClasses}>{t("settings.api.acp.agent")}</div>
        <p className="settings-description mb-2">{t("settings.api.acp.description")}</p>
        <div className="flex flex-wrap gap-2" role="group" aria-label={t("settings.api.acp.agent")}>
          {agents.map(agent => (
            <button key={agent.agent} type="button" aria-pressed={agent.agent === selected}
              onClick={() => chooseAgent(agent.agent)}
              className={clsx("rounded-lg border px-3 py-2 text-start text-sm transition-colors",
                agent.agent === selected
                  ? "border-[var(--color-accent)] bg-[var(--color-accent)]/10 text-[var(--color-accent)]"
                  : "border-[var(--color-border)] text-[var(--color-text-secondary)] hover:border-[var(--color-accent)]")}>
              <span className="block font-medium">{agent.name}</span>
              <span className="block text-xs opacity-75">{t(`settings.api.acp.status.${agent.status}`)}</span>
            </button>
          ))}
          <button type="button" aria-pressed={selected === CUSTOM} onClick={() => chooseAgent(CUSTOM)}
            className={clsx("rounded-lg border px-3 py-2 text-start text-sm transition-colors",
              selected === CUSTOM
                ? "border-[var(--color-accent)] bg-[var(--color-accent)]/10 text-[var(--color-accent)]"
                : "border-[var(--color-border)] text-[var(--color-text-secondary)] hover:border-[var(--color-accent)]")}>
            <span className="block font-medium">{t("settings.api.acp.custom")}</span>
            <span className="block text-xs opacity-75">{t("settings.api.acp.custom_hint")}</span>
          </button>
        </div>
        {failed && <p role="alert" className="mt-2 text-sm text-red-300">{t("settings.api.acp.detect_failed")}</p>}
      </div>

      {current && current.status !== "available" && (
        <div role="status" className="rounded-lg border border-[var(--color-border)] px-3 py-2 text-sm text-[var(--color-text-secondary)]">
          <p>{t(`settings.api.acp.setup.${current.status}`, { name: current.name })}</p>
          <code className="mt-1 block select-all break-all font-mono text-xs text-[var(--color-text-primary)]">
            {current.install_command}
          </code>
        </div>
      )}

      {selected === CUSTOM && (
        <div className="grid gap-3 sm:grid-cols-2">
          <label className={labelClasses}>
            {t("settings.api.acp.command")}
            <input type="text" className={clsx(inputClasses, "mt-2 font-mono")} placeholder="my-acp-agent"
              value={extraString(provider, "acp_command")}
              onChange={event => setExtra("acp_command", event.target.value)} />
          </label>
          <label className={labelClasses}>
            {t("settings.api.acp.args")}
            <input type="text" className={clsx(inputClasses, "mt-2 font-mono")} placeholder="acp"
              value={extraString(provider, "acp_args")}
              onChange={event => setExtra("acp_args", event.target.value)} />
          </label>
        </div>
      )}
      <p className="settings-description">{t("settings.api.acp.safety")}</p>
    </div>
  );
}
