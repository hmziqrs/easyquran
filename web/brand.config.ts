import { defineConfig } from "@hmziqrs/brand-check";

export default defineConfig({
  since: "69125ca6",
  theme: "src/routes/layout.css",
  scopes: [
    {
      name: "migrated",
      paths: [
        "src/lib/components/footer",
        "src/lib/components/layout/Band.svelte",
        "src/lib/config/brand-site.ts",
      ],
      stylesheet: "src/routes/layout.css",
      profile: "hmziq",
      enable: ["comments"],
    },
  ],
});
