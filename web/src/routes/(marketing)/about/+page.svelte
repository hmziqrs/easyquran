<script lang="ts">
  import AboutPage from "@hmziqrs/brand-svelte/blocks/content/about-page.svelte";
  import type { AboutIcon, AboutPageData } from "@hmziqrs/brand-core/about-page";
  import { page } from "$app/state";
  import { Seo } from "#lib/components/index.js";
  import { SITE } from "#lib/config/site.js";  import { resolveAboutCopy } from "#lib/i18n/about-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  let { data } = $props();

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveAboutCopy(locale, data.counts));

  const FEATURE_ICONS: readonly AboutIcon[] = ["book", "rows", "bookmark"];

  const aboutData: AboutPageData = $derived({
    title: copy.heading,
    paragraphs: [copy.intro],
    groups: [
      {
        id: "features",
        cols: 3,
        items: copy.features.map((feature, i) => ({
          id: feature.id,
          icon: FEATURE_ICONS[i] ?? "book",
          body: feature.body,
        })),
      },
      {
        id: "sources",
        heading: copy.sourcesHeading,
        cols: 2,
        note: copy.sourcesNote,
        items: [
          {
            id: "arabic",
            icon: "book",
            title: copy.sourcesArabic,
            links: [
              { label: "Tanzil.net", href: SITE.tanzilUrl },
              { label: "quran.com", href: "https://quran.com" },
              { label: "Dar Al-Islam" },
              { label: "Naveed Ahmad" },
              { label: "Al Quran Cloud", href: "https://alquran.cloud" },
            ],
          },
          {
            id: "translations",
            icon: "file",
            title: copy.sourcesTranslations,
            links: [
              { label: "Tanzil.net", href: SITE.tanzilUrl },
              { label: "QuranEnc", href: "https://quranenc.com" },
              { label: "QUL (Tarteel)", href: "https://qul.tarteel.ai" },
            ],
          },
          {
            id: "transliteration",
            icon: "rows",
            title: copy.sourcesTransliteration,
            body: copy.transliterationCredit,
          },
        ],
      },
    ],
    closing: [
      [
        "p",
        `${copy.creditProjectBy} [hmziq.rs](${SITE.ownerUrl}). [${copy.cta}](${publicHref("/contact")})`,
      ],
    ],
  });
</script>

<Seo
  path="/about"
  schemaSubtype="AboutPage"
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<AboutPage data={aboutData} class="pt-12 pb-16 md:pt-24" />
