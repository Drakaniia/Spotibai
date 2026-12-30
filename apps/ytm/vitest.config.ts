import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [
    sveltekit({
      adapter: adapter({ fallback: "index.html" }),
      alias: { $lib: "src/lib" },
    }),
  ],
  resolve: {
    conditions: ["browser"],
  },
  test: {
    include: ["src/**/*.test.ts"],
  },
});
