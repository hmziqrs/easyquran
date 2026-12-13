import { defineConfig } from "@hmziqrs/brand-check";

export default defineConfig({
  since: "32b0ad88",
  theme: "src/routes/layout.css",
  scopes: [
    {
      name: "migrated",
      paths: [
        "src/lib/components/brand/Brand.svelte",
        "src/lib/components/footer",
        "src/lib/components/layout/Band.svelte",
        "src/lib/components/layout/Page.svelte",
        "src/lib/components/layout/PageHeader.svelte",
        "src/lib/components/nav",
        "src/lib/config/brand-site.ts",
        "src/lib/home/LandingCards.svelte",
        "src/routes/(application)/_reader/IndexTabs.svelte",
        "src/routes/(application)/juz/+page.svelte",
        "src/routes/(marketing)/about/+page.svelte",
        "src/routes/(marketing)/contact/+page.svelte",
        "src/routes/(marketing)/faq/+page.svelte",
        "src/routes/(marketing)/privacy/+page.svelte",
        "src/routes/(marketing)/terms/+page.svelte",
        "src/routes/appeal",
        "src/routes/newsletter/confirm/+page.svelte",
        "src/routes/report/+page.svelte",
      ],
      stylesheet: "src/routes/layout.css",
      profile: "hmziq",
      enable: ["comments"],
    },
  ],
});
