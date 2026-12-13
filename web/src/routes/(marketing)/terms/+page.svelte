<script lang="ts">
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

  <div class="flex flex-col gap-6">
    {#each copy.sections as section (section.id)}
      <div class="flex flex-col gap-2">
        <h2 class="text-lede font-medium text-foreground">{section.heading}</h2>
        <p class="text-body text-foreground-secondary">{section.body}</p>
      </div>
    {/each}
  </div>

  <div class="h-px bg-border-strong"></div>

  <p class="text-body text-foreground-secondary">
    {copy.outroPrompt}
    <a
      href={publicHref("/privacy")}
      class="text-primary underline underline-offset-2 hover:text-primary-hover"
    >
      {copy.outroLink}</a
    >.
  </p>
</Page>
