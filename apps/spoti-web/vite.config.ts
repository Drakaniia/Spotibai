import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const rootUrl = (rel: string) => fileURLToPath(new URL(rel, import.meta.url));
const tauriConf = JSON.parse(
  readFileSync(rootUrl("./src-tauri/tauri.conf.json"), "utf8"),
) as { version?: string };
const appVersion = tauriConf.version ?? "0.0.0";

const ENTRIES = {
  desktop: {
    entry: rootUrl("./src/chrome/desktopChrome.svelte.ts"),
    name: "spotibaiDesktopChromeBundle",
    fileName: "desktop_chrome.js",
  },
  lockdown: {
    entry: rootUrl("./src/lockdown/lockdown.svelte.ts"),
    name: "spotibaiLockdownBundle",
    fileName: "lockdown.js",
  },
  downloads: {
    entry: rootUrl("./src/downloads/downloadsEntry.svelte.ts"),
    name: "spotibaiDownloadsBundle",
    fileName: "downloads.js",
  },
} as const;

export default defineConfig(({ mode }) => {
  const key =
    mode === "lockdown"
      ? "lockdown"
      : mode === "downloads"
        ? "downloads"
        : "desktop";
  const target = ENTRIES[key];

  return {
    plugins: [
      svelte({
        compilerOptions: {
          runes: true,
          css: "injected",
        },
      }),
    ],
    define: {
      __APP_VERSION__: JSON.stringify(appVersion),
    },
    build: {
      outDir: rootUrl("./src-tauri/assets"),
      emptyOutDir: false,
      target: "es2022",
      minify: true,
      lib: {
        entry: target.entry,
        name: target.name,
        formats: ["iife"],
        fileName: () => target.fileName,
      },
    },
  };
});
