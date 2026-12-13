<script lang="ts">
  import { page } from "$app/state";
  import { Page, PageHeader, Panel, Seo } from "#lib/components/index.js";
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

  <Panel variant="soft" class="rounded-card border-0 px-6 py-4 text-body text-primary">
    {summary}
  </Panel>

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
      href={publicHref("/contact")}
      class="text-primary underline underline-offset-2 hover:text-primary-hover"
    >
      {copy.outroLink}</a
    >.
  </p>
</Page>
