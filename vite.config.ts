import path from "path";
import { cp } from "node:fs/promises";
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const host = process.env.TAURI_DEV_HOST;
const desktopBuild = Boolean(process.env.TAURI_ENV_PLATFORM);

// `--mode nolive2d` builds the first release without the proprietary Live2D Cubism Core:
// no Cubism script, no Hiyori previews and no Live2D viewer.
export default defineConfig(async ({ mode }) => {
  const steam = mode === "steam";
  const noLive2d = mode === "nolive2d";
  const hideLive2d = noLive2d || (steam && process.env.KOKORO_STEAM_NO_LIVE2D === "1");
  const hasHiyori = !hideLive2d && (!steam || process.env.KOKORO_STEAM_NO_HIYORI !== "1");
  const hasDefaultVrm = !steam || process.env.KOKORO_STEAM_NO_DEFAULT_VRM !== "1";
  return {
  define: {
    "import.meta.env.KOKORO_HAS_HIYORI": JSON.stringify(hasHiyori),
    "import.meta.env.KOKORO_HAS_DEFAULT_VRM": JSON.stringify(hasDefaultVrm),
  },
  plugins: [
    hideLive2d && {
      name: "omit-cubism",
      enforce: "pre" as const,
      load(id) {
        if (id.endsWith("/live2d/Live2DViewerLoader.tsx")) return "export default function Disabled(){return null}";
      },
    },
    react(),
    tailwindcss(),
    steam && {
      name: "steam-locales",
      enforce: "pre" as const,
      transform(source, id) {
        if (!/\/src\/ui\/locales\/[^/]+\.json$/.test(id)) return;
        const catalog = JSON.parse(source);
        delete catalog.settings.jailbreak;
        delete catalog.settings.tabs.jailbreak;
        return JSON.stringify(catalog);
      },
    },
    (desktopBuild || steam || noLive2d) && {
      name: "desktop-public-assets",
      apply: "build" as const,
      async writeBundle({ dir }) {
        if (!dir) return;
        // The live2d:// handler reads these from Tauri's resource directory.
        // Keep the web build standalone without embedding models twice on desktop.
        const publicDir = path.resolve(__dirname, "public");
        const models = path.join(publicDir, "live2d");
        const previews = path.join(publicDir, "avatar-previews");
        await cp(publicDir, dir, { recursive: true, filter: source => {
          if (source === models) return false;
          const name = path.basename(source);
          if (hideLive2d && name === "live2dcubismcore.min.js") return false;
          if (path.dirname(source) === previews) {
            if (name.startsWith("vrm-")) return hasDefaultVrm;
            if (name.startsWith("hiyori-")) return hasHiyori;
          }
          return true;
        } });
      },
    },
  ],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
        protocol: "ws",
        host,
        port: 1421,
      }
      : undefined,
    watch: {
      // 3. ignore Rust build files and the isolated desktop test database/config.
      ignored: ["**/src-tauri/**", "**/output/playwright/chat-lifecycle/**"],
    },
  },
  build: {
    copyPublicDir: !desktopBuild && !steam && !noLive2d,
    rollupOptions: {
      input: {
        main: path.resolve(__dirname, "index.html"),
        pet: path.resolve(__dirname, "src/windows/pet.html"),
        bubble: path.resolve(__dirname, "src/windows/bubble.html"),
      },
      output: {
        entryFileNames: 'assets/[name]-[hash].js',
        // Keep both halves of Three.js behind the VRM viewer's lazy import.
        manualChunks(id) {
          if (id.endsWith("/three/build/three.core.js")) return "three-core";
          if (id.endsWith("/three/build/three.module.js")) return "three-webgl";
        },
      },
    },
  },
  test: {
    include: [
      "src/**/*.{test,spec}.{ts,tsx}",
      "scripts/**/*.{test,spec}.{js,mjs,ts}",
    ],
    exclude: ["**/node_modules/**", "**/.worktrees/**", "**/dist/**", "**/src-tauri/**"],
  },
  };
});
