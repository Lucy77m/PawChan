// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { commands, type HarnessIntegrationStatus_Serialize } from "@/lib/generated/ipc";
import HarnessTab from "./HarnessTab";

vi.mock("react-i18next", () => ({
    useTranslation: () => ({
        t: (key: string, options?: { path?: string; name?: string }) =>
            options?.path ? `${key}:${options.path}` : key,
    }),
}));
vi.mock("../../../lib/kokoro-bridge", () => ({
    getKokoroErrorMessage: (reason: unknown) => String(reason),
}));
vi.mock("@/lib/generated/ipc", () => ({
    commands: {
        getHarnessIntegrations: vi.fn(),
        installHarnessIntegration: vi.fn(),
        uninstallHarnessIntegration: vi.fn(),
        setAntigravityApprovalGuard: vi.fn(),
    },
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const statuses: HarnessIntegrationStatus_Serialize[] = [
    {
        harness: "claude-code",
        installed: true,
        mode: "hooks",
        config_path: "C:/Users/me/.claude/settings.json",
        config_exists: true,
        events: ["PreToolUse", "PermissionRequest"],
        backup_count: 1,
        latest_backup: "C:/PawChan/backups/claude-100.json",
        warning: null,
        antigravity_approval: null,
    },
    {
        harness: "codex",
        installed: false,
        mode: "hooks",
        config_path: "C:/Users/me/.codex/hooks.json",
        config_exists: false,
        events: [],
        backup_count: 0,
        latest_backup: null,
        warning: null,
        antigravity_approval: null,
    },
    {
        harness: "antigravity",
        installed: false,
        mode: "hooks",
        config_path: "C:/Users/me/.gemini/config/hooks.json",
        config_exists: false,
        events: ["SessionStart", "PreInvocation", "PreToolUse", "PostToolUse", "PostInvocation", "Stop"],
        backup_count: 0,
        latest_backup: null,
        warning: null,
        antigravity_approval: {
            approval_guard_enabled: false,
            approval_tools: ["run_command"],
        },
    },
    {
        harness: "deepseek-harness",
        installed: false,
        mode: "plugin",
        config_path: "C:/Users/me/.dsh/plugins/pawchan",
        config_exists: false,
        events: [],
        backup_count: 0,
        latest_backup: null,
        warning: null,
        antigravity_approval: null,
    },
];

let host: HTMLDivElement;
let root: Root;

const flush = () => act(async () => { await Promise.resolve(); });

const buttonWithText = (text: string): HTMLButtonElement => {
    const button = Array.from(host.querySelectorAll("button"))
        .find(element => element.textContent?.trim() === text);
    expect(button).toBeDefined();
    return button as HTMLButtonElement;
};

beforeEach(() => {
    vi.mocked(commands.getHarnessIntegrations).mockReset().mockResolvedValue(statuses);
    vi.mocked(commands.installHarnessIntegration).mockReset();
    vi.mocked(commands.uninstallHarnessIntegration).mockReset();
    vi.mocked(commands.setAntigravityApprovalGuard).mockReset();
    host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
});

afterEach(async () => {
    await act(async () => root.unmount());
    host.remove();
});

it("lists the four core harnesses with connection state and backups", async () => {
    await act(async () => { root.render(<HarnessTab />); });
    await flush();
    expect(host.textContent).toContain("settings.harness.kinds.claude_code");
    expect(host.textContent).toContain("settings.harness.kinds.deepseek_harness");
    expect(host.textContent).toContain("settings.harness.status.connected");
    expect(host.textContent).toContain("C:/Users/me/.claude/settings.json");
    expect(host.textContent).toContain("PreToolUse");
    expect(host.textContent).toContain("settings.harness.mode.plugin");
});

it("installs an integration, reports the backup and refreshes the list", async () => {
    vi.mocked(commands.installHarnessIntegration).mockResolvedValue({
        harness: "codex",
        installed: true,
        config_path: "C:/Users/me/.codex/hooks.json",
        backup_path: "C:/PawChan/backups/codex-101.json",
    });
    const installed = statuses.map(status => status.harness === "codex"
        ? { ...status, installed: true, config_exists: true, backup_count: 1 }
        : status);
    vi.mocked(commands.getHarnessIntegrations)
        .mockResolvedValueOnce(statuses)
        .mockResolvedValueOnce(installed);

    await act(async () => { root.render(<HarnessTab />); });
    await flush();
    await act(async () => { buttonWithText("settings.harness.action.install").click(); });
    await flush();

    expect(commands.installHarnessIntegration).toHaveBeenCalledWith("codex");
    expect(host.textContent).toContain("settings.harness.notice.installed");
    expect(host.textContent).toContain("C:/PawChan/backups/codex-101.json");
    expect(commands.getHarnessIntegrations).toHaveBeenCalledTimes(2);
});

it("uninstalls an installed integration and surfaces failures", async () => {
    vi.mocked(commands.uninstallHarnessIntegration).mockRejectedValue("remove failed");
    await act(async () => { root.render(<HarnessTab />); });
    await flush();

    expect(buttonWithText("settings.harness.action.uninstall")).toBeDefined();
    await act(async () => { buttonWithText("settings.harness.action.uninstall").click(); });
    await flush();

    expect(commands.uninstallHarnessIntegration).toHaveBeenCalledWith("claude-code");
    expect(host.textContent).toContain("remove failed");
});

it("shows the read-only Codex config warning without hiding the install action", async () => {
    const withWarning = statuses.map(status => status.harness === "codex"
        ? {
            ...status,
            warning: "Codex config C:/Users/me/.codex/config.toml sets `[features] hooks = false`.",
        }
        : status);
    vi.mocked(commands.getHarnessIntegrations).mockResolvedValue(withWarning);

    await act(async () => { root.render(<HarnessTab />); });
    await flush();

    const note = host.querySelector('[role="note"]');
    expect(note?.textContent).toContain("hooks = false");
    expect(buttonWithText("settings.harness.action.install")).toBeDefined();
});

it("saves the Antigravity approval guard policy with listed tools", async () => {
    const enabledStatuses = statuses.map(status => status.harness === "antigravity"
        ? {
            ...status,
            antigravity_approval: {
                approval_guard_enabled: true,
                approval_tools: ["run_command", "write_file"],
            },
        }
        : status);
    vi.mocked(commands.getHarnessIntegrations)
        .mockReset()
        .mockResolvedValueOnce(statuses)
        .mockResolvedValue(enabledStatuses);
    vi.mocked(commands.setAntigravityApprovalGuard).mockImplementation(async (enabled, tools) => ({
        approval_guard_enabled: enabled,
        approval_tools: tools.length > 0 ? tools : ["run_command"],
    }));

    await act(async () => { root.render(<HarnessTab />); });
    await flush();

    expect(host.textContent).toContain("settings.harness.antigravity.guardTitle");
    expect(host.textContent).toContain("settings.harness.antigravity.guardDisabledHint");

    const checkbox = host.querySelector('input[type="checkbox"]') as HTMLInputElement;
    const toolsInput = host.querySelector('input[type="text"]') as HTMLInputElement;
    expect(checkbox.checked).toBe(false);
    expect(toolsInput.value).toBe("run_command");

    await act(async () => { checkbox.click(); });
    await act(async () => {
        const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
        setter?.call(toolsInput, "run_command, write_file");
        toolsInput.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await act(async () => { buttonWithText("settings.harness.antigravity.guardSave").click(); });
    await flush();

    expect(commands.setAntigravityApprovalGuard).toHaveBeenCalledWith(
        true,
        ["run_command", "write_file"],
    );
    expect(host.textContent).toContain("settings.harness.antigravity.guardSaved");
    expect(host.textContent).toContain("settings.harness.antigravity.guardEnabledHint");
    expect(commands.getHarnessIntegrations).toHaveBeenCalledTimes(2);
});
