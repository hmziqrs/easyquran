<script lang="ts">
  import LegalDocument from "@hmziqrs/brand-svelte/blocks/content/legal-document.svelte";
  import type { LegalDocument as LegalDocumentData } from "@hmziqrs/brand-core/legal-page";
  import { page } from "$app/state";
  import { Seo } from "#lib/components/index.js";
  import { resolvePrivacyCopy, resolvePrivacySummary } from "#lib/i18n/privacy-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolvePrivacyCopy(locale));
  const summary = $derived(resolvePrivacySummary(locale));

  const legalDoc: LegalDocumentData = $derived({
    id: "privacy",
    title: copy.heading,
    updated: "2026-07-30",
    lede: summary,
    sections: copy.sections.map((section) => ({
      id: section.id,
      title: section.heading,
      blocks: [["p", section.body] as const],
    })),
    ask: copy.outroPrompt,
    close: { label: copy.outroLink, href: publicHref("/contact") },
  });
</script>

<Seo
  path="/privacy"
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<LegalDocument doc={legalDoc} class="pt-12 pb-16 md:pt-24 md:pb-24" />
