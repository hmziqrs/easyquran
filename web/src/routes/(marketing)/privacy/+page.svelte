<script lang="ts">
  import { LegalSection, Notice } from "@hmziqrs/brand-svelte";
  import { page } from "$app/state";
  import { Page, PageHeader, Seo } from "#lib/components/index.js";
  import { resolvePrivacyCopy, resolvePrivacySummary } from "#lib/i18n/privacy-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolvePrivacyCopy(locale));
  const summary = $derived(resolvePrivacySummary(locale));
</script>

<Seo
  path="/privacy"
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<Page>
  <PageHeader
    eyebrow={copy.eyebrow}
    title={copy.heading}
    meta={`${copy.updated} · ${copy.placeholderNote}`}
  />

  <Notice tone="info" title={copy.eyebrow}>
    {summary}
  </Notice>

  <div class="flex flex-col gap-8">
    {#each copy.sections as section, i (section.id)}
      <LegalSection n={i + 1} title={section.heading.replace(/^[0-9٠-٩]+\.\s*/, "")}>
        <p class="text-body text-foreground-secondary">{section.body}</p>
      </LegalSection>
    {/each}
  </div>

  <p class="border-t border-border pt-6 text-body text-foreground-secondary">
    {copy.outroPrompt}
    <a
      href={publicHref("/contact")}
      class="text-primary underline underline-offset-2 hover:text-primary-hover"
    >
      {copy.outroLink}</a
    >.
  </p>
</Page>
