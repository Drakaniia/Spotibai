import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";

const rootUrl = (rel: string) => fileURLToPath(new URL(rel, import.meta.url));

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
