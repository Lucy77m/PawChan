// pattern: Functional Core
import type { McpServerConfig } from "@/lib/kokoro-bridge";

export const AGENT_DESKTOP_NAME = "agent-desktop";

/** Shown for the user to run themselves; PawChan never installs it. */
export const AGENT_DESKTOP_INSTALL = "npm install -g agent-desktop";

/** `--read-only` makes the server itself refuse to offer anything that changes the machine. */
export function agentDesktopConfig(allowControl: boolean): McpServerConfig {
    return {
        name: AGENT_DESKTOP_NAME,
        command: AGENT_DESKTOP_NAME,
        args: allowControl ? ["mcp"] : ["mcp", "--read-only"],
        enabled: true,
    };
}
