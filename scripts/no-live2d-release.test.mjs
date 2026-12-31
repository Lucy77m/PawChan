import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import viteConfig from "../vite.config";

const root = fileURLToPath(new URL("../", import.meta.url));
const read = file => path.join(root, file);

describe("first release without Live2D", () => {
  it("disables Hiyori and drops the Cubism loader in nolive2d mode", async () => {
    const config = await viteConfig({ mode: "nolive2d", command: "build" });
    expect(config.define["import.meta.env.KOKORO_HAS_HIYORI"]).toBe("false");
    expect(config.define["import.meta.env.KOKORO_HAS_DEFAULT_VRM"]).toBe("true");
    expect(config.plugins.map(plugin => plugin && plugin.name)).toContain("omit-cubism");
    expect(config.build.copyPublicDir).toBe(false);
  });

  it("keeps Hiyori in the default production build", async () => {
    const config = await viteConfig({ mode: "production", command: "build" });
    expect(config.define["import.meta.env.KOKORO_HAS_HIYORI"]).toBe("true");
    expect(config.plugins.map(plugin => plugin && plugin.name)).not.toContain("omit-cubism");
  });

  it("ships the Tauri no-Live2D overlay without the Live2D resource directory", () => {
    const base = JSON.parse(readFileSync(read("src-tauri/tauri.conf.json"), "utf8"));
    const overlay = JSON.parse(readFileSync(read("src-tauri/tauri.nolive2d.conf.json"), "utf8"));
    expect(overlay.build.beforeBuildCommand).toBe("npm run build -- --mode nolive2d");
    expect(overlay.bundle.resources["../public/live2d"]).toBeNull();
    expect(base.bundle.resources["../public/live2d"]).toBe("live2d");
    expect(overlay.bundle.resources["../public/live2d/hiyori/NOTICE.md"]).toBe("licenses/hiyori/NOTICE.md");
  });
});
