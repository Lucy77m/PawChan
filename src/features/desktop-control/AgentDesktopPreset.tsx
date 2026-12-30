// pattern: Imperative Shell
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { addMcpServer, getKokoroErrorMessage } from "@/lib/kokoro-bridge";
import { AGENT_DESKTOP_INSTALL, agentDesktopConfig } from "./preset";

/** One-click MCP setup for `agent-desktop`. Looking is the default; control is opted into. */
export default function AgentDesktopPreset({ added, onAdded }: { added: boolean; onAdded: () => void }) {
    const { t } = useTranslation();
    const [allowControl, setAllowControl] = useState(false);
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const add = async () => {
        setSaving(true);
        setError(null);
        try {
            await addMcpServer(agentDesktopConfig(allowControl));
            onAdded();
        } catch (reason) {
            setError(getKokoroErrorMessage(reason));
        } finally {
            setSaving(false);
        }
    };

    return (
        <div data-agent-desktop-preset className="space-y-2 rounded-lg border border-[var(--color-border)] px-4 py-3 text-xs">
            <div className="text-sm font-semibold text-[var(--color-text-primary)]">{t("desktopControl.preset.title")}</div>
            <p className="leading-5 text-[var(--color-text-muted)]">{t("desktopControl.preset.hint")}</p>
            <code className="block select-all break-all rounded-md bg-black/10 px-2 py-1">{AGENT_DESKTOP_INSTALL}</code>
            <label className="flex items-start gap-2 text-[var(--color-text-secondary)]">
                <input type="checkbox" className="mt-0.5" checked={allowControl}
                    onChange={(event) => setAllowControl(event.target.checked)} />
                <span>{t("desktopControl.preset.allow_control")}</span>
            </label>
            {error && <p role="alert" className="break-words text-red-400">{error}</p>}
            <button type="button" disabled={saving} onClick={() => void add()}
                className="rounded-lg border border-[var(--color-border)] px-3 py-1.5 hover:border-[var(--color-accent)] disabled:opacity-50">
                {t(added ? "desktopControl.preset.update" : "desktopControl.preset.add")}
            </button>
        </div>
    );
}
