import { brandI18n, brandLucide, brandTextures } from "@hmziqrs/brand-core/vite";
import adapter from "@sveltejs/adapter-bun";
import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

import { paraglideOptions } from "./paraglide.config.js";
import { releaseVersion } from "./release-version.ts";
import { previewSecurityHeaders } from "./vite-plugin-preview-headers.ts";
import { quranArtifacts } from "./vite-plugin-quran.ts";

export default defineConfig({
  // why: adapter-bun externalizes `dependencies`, but the web image ships no node_modules.
  ssr: {
    external: ["@resvg/resvg-js"],
    noExternal: [
      "@hmziqrs/brand-core",
      "@hmziqrs/brand-svelte",
      "clsx",
      "es-toolkit",
      "firebase",
      "tailwind-merge",
      "tailwind-variants",
      "valibot",
    ],
  },
  build: {
    cssTarget: ["chrome120", "safari16.4", "firefox120"],
    // why: the CSP has no `font-src`, so a font inlined as a `data:` URL is blocked.
    assetsInlineLimit: (filePath) => (/\.(?:woff2?|ttf|otf|eot)$/iu.test(filePath) ? false : undefined),
  },
  optimizeDeps: {
    // why: Vite's dep scan never crawls `new Worker(new URL(...))`, and a mid-session re-optimize breaks the live page.
    include: ["@sqlite.org/sqlite-wasm"],
  },
  server: {
    // why: production Traefik strips /api before the API, and the API only allows localhost:5173 when CONSUMER_PORT=5173.
    proxy: {
      "/api": {
        target: "http://127.0.0.1:8888",
        rewrite: (path) => path.replace(/^\/api/, ""),
      },
    },
  },
  plugins: [
    previewSecurityHeaders(),
    quranArtifacts(),
    brandTextures({ emit: false }),
    tailwindcss(),
    brandI18n({ paraglide: paraglideOptions, sources: false }),
    brandLucide({ packages: ["@lucide/svelte"] }),
    sveltekit({
      version: {
        name: releaseVersion(),
        pollInterval: 0,
      },
      compilerOptions: {
        runes: ({ filename }) => (filename.split(/[/\\]/).includes("node_modules") ? undefined : true),
      },
      serviceWorker: {
        // why: kit 3 dropped the `files` filter, so precache exclusions live in service-worker.ts PRECACHE_FILES.
        register: false,
      },
      adapter: adapter({
        precompress: true,
      }),
      prerender: {
        // why: kit fails prerender_unseen_routes for prerenderable routes no crawled HTML links to.
        entries: [
          "/",
          "/og.png",
          "/azkar",
          "/sitemap.xml",
          "/sitemap-index.xml",
          "/sitemap-0.xml",
          "/llms.txt",
          "/llms-full.txt",
          "/account",
          "/login",
          "/register",
          "/forgot-password",
          "/verify-email",
          "/firebase-config.js",
        ],
        handleMissingId: "fail",
      },
    }),
  ],
});
