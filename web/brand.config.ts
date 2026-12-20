import { defineConfig } from "@hmziqrs/brand-check";

export default defineConfig({
  theme: "src/routes/layout.css",
  scopes: [
    {
      name: "web",
      paths: ["src"],
      stylesheet: "src/routes/layout.css",
      profile: "hmziq",
      enable: ["comments", "grey-surface", "wrapper"],
      ban: [
        "bg-surface",
        "bg-surface-raised",
        "bg-card",
        "bg-bg-2",
        "text-fg-2",
        "border-line-2",
        "zoom-in-95",
        "zoom-out-95",
        "slide-in-from-top-2",
        "slide-in-from-bottom-2",
        "slide-in-from-left-2",
        "slide-in-from-right-2",
      ],
      exempt: {
        "*": ["src/lib/paraglide/**", "src/lib/i18n/m/**"],
        colors: [
          "src/routes/layout.css",
          "src/lib/quran/view/tajweed.ts",
          "src/lib/share/verse-card.ts",
          "src/lib/theme/__tests__/derive.test.ts",
          "src/lib/settings/__tests__/settings-document.test.ts",
        ],
        scale: [
          "src/routes/(application)/_reader/Sidebar.svelte",
          "src/lib/share/verse-card.ts",
          "src/routes/(application)/_reader/IndoPakAyah.svelte",
          "src/routes/(application)/_reader/ReadingAyah.svelte",
          "src/routes/(application)/_reader/StackedLanes.svelte",
          "src/routes/(application)/_reader/VerseRow.svelte",
          "src/routes/(application)/settings/_components/ReadingSection.svelte",
          "src/routes/layout.css",
        ],
      },
    },
    {
      name: "scripts",
      paths: [
        "scripts",
        "server.ts",
        "brand.config.ts",
        "oxlint.config.ts",
        "paraglide.config.js",
        "vite.config.ts",
        "vitest.config.ts",
        "vite-plugin-preview-headers.ts",
        "vite-plugin-quran.ts",
      ],
      rules: ["suppressions"],
      enable: ["comments"],
    },
  ],
});
