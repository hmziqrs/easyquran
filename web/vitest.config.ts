import { resolve } from "node:path";

import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vitest/config";

import { quranArtifacts } from "./vite-plugin-quran.ts";
import { releaseVersion } from "./vite-plugin-release.ts";

export default defineConfig({
  plugins: [quranArtifacts(), releaseVersion(), sveltekit()],
  resolve: {
    alias: {
      $paraglide: resolve(import.meta.dirname, "src/lib/paraglide"),
    },
    conditions: ["browser"],
  },
  test: {
    environment: "happy-dom",
    include: ["src/**/*.{test,spec}.ts"],
    server: {
      deps: {
        inline: ["@hmziqrs/brand-core", "@hmziqrs/brand-svelte"],
      },
    },
    // why: bits-ui schedules a 24ms body-scroll-lock cleanup that can outlive a test file's happy-dom.
    setupFiles: ["./src/test-setup.ts"],
  },
});
