<script lang="ts">
  import { Question, Questions } from "@hmziqrs/brand-svelte";
  import { page } from "$app/state";
  import { Page, PageHeader, Seo } from "#lib/components/index.js";
  import { resolveFaqCopy } from "#lib/i18n/faq-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveFaqCopy(locale));
</script>

<Seo
  path="/faq"
  faq={copy.entries}
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<Page measure="wide">
  <div class="max-w-[52rem]">
    <PageHeader eyebrow={copy.eyebrow} title={copy.heading} />
  </div>

  <Questions>
    {#each copy.entries as entry, i (entry.id)}
      <Question number={i + 1} question={entry.q} open={i === 0}>
        <p class="text-body text-foreground-secondary">{entry.a}</p>
      </Question>
    {/each}
  </Questions>

  <p class="text-body text-foreground-secondary">
    {copy.missingPrompt}
    <a
      href={publicHref("/contact")}
      class="text-primary underline underline-offset-2 hover:text-primary-hover"
    >
      {copy.missingLink}</a
    >.
  </p>
</Page>
