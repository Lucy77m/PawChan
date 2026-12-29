// @vitest-environment jsdom
import { act, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createProvider, providerToSetup } from "@/features/onboarding/provider-setup-core";
import type { LlmProviderConfig } from "@/lib/kokoro-bridge";
import { AcpAgentSettings } from "./AcpAgentSettings";

vi.mock("react-i18next", async () => (await import("@/ui/locales/zh-test-translation")).mockChineseTranslation());
vi.mock("@/lib/kokoro-bridge", () => ({
    listAcpAgents: vi.fn(async () => [
        { agent: "claude", name: "Claude Code", status: "adapter_missing", command: "claude-agent-acp", install_command: "npm install -g adapter" },
        { agent: "opencode", name: "OpenCode", status: "available", command: "opencode", install_command: "npm install -g opencode-ai" },
    ]),
}));
(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLDivElement;
let root: Root;
let provider: LlmProviderConfig;
function Editor() {
    const [value, setValue] = useState<LlmProviderConfig>({ ...createProvider("acp", []), model: "sonnet" });
    provider = value;
    return <AcpAgentSettings provider={value} onChange={updates => setValue({ ...value, ...updates })} />;
}
const choose = (name: string) => act(async () =>
    [...host.querySelectorAll("button")].find(item => item.textContent?.includes(name))!.click());

beforeEach(async () => {
    host = document.createElement("div");
    root = createRoot(host);
    await act(async () => root.render(<Editor />));
});
afterEach(() => act(() => root.unmount()));

it("explains what is missing and forgets another agent's model", async () => {
    expect(host.textContent).toContain("npm install -g adapter");
    await choose("OpenCode");
    expect(host.textContent).not.toContain("npm install");
    expect(provider.extra).toEqual({ acp_agent: "opencode" });
    expect(provider.model).toBeUndefined();
});

it("lets the user name another ACP agent", async () => {
    await choose("其他");
    const input = host.querySelector<HTMLInputElement>('input[placeholder="my-acp-agent"]')!;
    await act(async () => {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, "gemini");
        input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    expect(provider.extra).toEqual({ acp_agent: "custom", acp_command: "gemini" });
});

it("stays a keyless provider without PawChan's tools when saved", () => {
    expect(provider).toMatchObject({ id: "acp", provider_type: "acp", supports_native_tools: false });
    expect(provider.api_key_env).toBeUndefined();
    expect(providerToSetup(provider)).toMatchObject({ providerType: "acp", apiKey: null, endpoint: "" });
});
