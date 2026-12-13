import { brandTextures } from "@hmziqrs/brand-core/vite";
import { paraglideVitePlugin } from "@inlang/paraglide-js";
import adapter from "@sveltejs/adapter-bun";
import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig, lazyPlugins } from "vite-plus";

import { paraglideOptions } from "./paraglide.config.js";
import { previewSecurityHeaders } from "./vite-plugin-preview-headers";
import { quranArtifacts } from "./vite-plugin-quran";

export default defineConfig({
  fmt: {
    printWidth: 100,
    tabWidth: 2,
    semi: true,
    singleQuote: false,
    trailingComma: "all",
    sortImports: {},
    sortTailwindcss: {},
    // why: quran.com mirror payloads are verified by byte size, so formatting them fails verify.
    ignorePatterns: ["static/qurancom/**"],
  },
  lint: {
    jsPlugins: [
      { name: "vite-plus", specifier: "vite-plus/oxlint-plugin" },
      { name: "anti-slop", specifier: "./.cache/anti-slop/index.ts" },
    ],
    rules: {
      "vite-plus/prefer-vite-plus-imports": "error",
      "no-nested-ternary": "error",
      "unicorn/no-nested-ternary": "error",
      "no-shadow": "error",
      // why: IndexedDB's `tx.error` is nullable, so a raw reject drops the reason.
      "prefer-promise-reject-errors": "error",
      "unicorn/no-array-callback-reference": "error",
      "unicorn/prefer-number-properties": "error",
      "no-floating-promises": "error",
      "no-misused-promises": "error",
      "no-misleading-character-class": "off",
      "typescript/no-meaningless-void-operator": "off",
      "anti-slop/no-chained-type-assertions": "error",
      "anti-slop/no-conditional-empty-object-spread": "error",
      "anti-slop/no-known-value-widening": "error",
      "anti-slop/no-module-mocking": "error",
      "anti-slop/no-object-parameters": "error",
      "anti-slop/no-reflect-apply": "error",
      "anti-slop/no-reflect-get": "error",
      "anti-slop/no-runtime-typeof": "error",
      "anti-slop/no-shape-in-symbol-names": "error",
      "anti-slop/no-unknown-parameters": "error",
      "anti-slop/no-unknown-returns": "error",
      "anti-slop/no-unknown-type-aliases": "error",
      "anti-slop/no-unsafe-dictionary-type": "error",
      "anti-slop/no-widen-then-assert": "error",
      "anti-slop/require-safety-comment-for-type-assertion": "error",
    },
    options: { typeAware: true, typeCheck: true },
  },
  // why: adapter-bun externalizes `dependencies`, but the web image ships no node_modules.
  ssr: {
    noExternal: [
      "@hmziqrs/brand-core",
      "@hmziqrs/brand-svelte",
      "clsx",
      "es-toolkit",
      "firebase",
      "simple-icons",
      "tailwind-merge",
      "tailwind-variants",
      "valibot",
    ],
  },
  build: {
    // why: the CSP has no `font-src`, so a font inlined as a `data:` URL is blocked.
    assetsInlineLimit: (filePath) =>
      /\.(?:woff2?|ttf|otf|eot)$/iu.test(filePath) ? false : undefined,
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
  plugins: lazyPlugins(() => [
    previewSecurityHeaders(),
    quranArtifacts(),
    brandTextures({ emit: ["copper-sweep", "carbon-twill"] }),
    tailwindcss(),
    paraglideVitePlugin(paraglideOptions),
    sveltekit({
      version: {
        pollInterval: 0,
      },
      compilerOptions: {
        runes: ({ filename }) =>
          filename.split(/[/\\]/).includes("node_modules") ? undefined : true,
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
          "/azkar",
          "/sitemap.xml",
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
  ]),
});
