import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vitest/config";

import { quranArtifacts } from "./vite-plugin-quran.ts";

export default defineConfig({
  plugins: [quranArtifacts(), sveltekit()],
  resolve: {
    conditions: ["browser"],
  },
  test: {
    environment: "happy-dom",
    include: ["src/**/*.{test,spec}.ts"],
    // why: bits-ui schedules a 24ms body-scroll-lock cleanup that can outlive a test file's happy-dom.
    setupFiles: ["./src/test-setup.ts"],
  },
});
