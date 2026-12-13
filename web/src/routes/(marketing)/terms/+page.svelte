<script lang="ts">
  import { LegalSection } from "@hmziqrs/brand-svelte";
  import { page } from "$app/state";
  import { Page, PageHeader, Seo } from "#lib/components/index.js";
  import { resolveTermsCopy } from "#lib/i18n/terms-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveTermsCopy(locale));
</script>

<Seo path="/terms" title={copy.seo.title} description={copy.seo.description} inLanguage={locale} />

<Page>
  <PageHeader
    eyebrow={copy.eyebrow}
    title={copy.heading}
    meta={`${copy.updated} · ${copy.placeholderNote}`}
  />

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
      href={publicHref("/privacy")}
      class="text-primary underline underline-offset-2 hover:text-primary-hover"
    >
      {copy.outroLink}</a
    >.
  </p>
</Page>
