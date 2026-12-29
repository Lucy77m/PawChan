// pattern: Functional Core
import zh from "./zh.json";

/** `react-i18next` for tests: real Chinese text, so a missing key fails the test. */
export function mockChineseTranslation() {
    const t = (key: string, values: Record<string, unknown> = {}) => {
        const text = key.split(".").reduce<unknown>((node, part) => (node as Record<string, unknown> | undefined)?.[part], zh);
        if (typeof text !== "string") throw new Error(`Missing translation: ${key}`);
        return text.replace(/{{(\w+)}}/g, (_, name: string) => String(values[name]));
    };
    const translation = { t, i18n: { language: "zh" } };
    return { useTranslation: () => translation };
}
