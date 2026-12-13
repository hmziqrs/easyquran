<script lang="ts">
  import { LegalSection, PostContents, SummaryBox } from "@hmziqrs/brand-svelte";
  import * as recipes from "@hmziqrs/brand-core/recipes";
  import { page } from "$app/state";
  import { Page, PageHeader, Seo } from "#lib/components/index.js";
  import { resolvePrivacyCopy, resolvePrivacySummary } from "#lib/i18n/privacy-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { cn } from "#lib/utils.js";

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolvePrivacyCopy(locale));
  const summary = $derived(resolvePrivacySummary(locale));

  function cleanHeading(text: string): string {
    return text.replace(/^[0-9٠-٩]+\.\s*/, "");
  }

  const contents = $derived(
    copy.sections.map((section) => ({
      id: section.id,
      label: cleanHeading(section.heading),
      depth: 2 as const,
    })),
  );
</script>

<Seo
  path="/privacy"
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<Page measure="wide">
  <PageHeader title={copy.heading} meta={`${copy.updated} · ${copy.placeholderNote}`} />

  <div class={cn("flex flex-col gap-12", recipes.rail)}>
    <div class="hidden min-w-0 lg:block">
      <PostContents items={contents} variant="rail" numbered class="sticky top-24" />
    </div>

    <div class="flex min-w-0 flex-col gap-12">
      <SummaryBox>{summary}</SummaryBox>

      <article class="flex min-w-0 flex-col gap-12">
        {#each copy.sections as section, i (section.id)}
          <LegalSection n={i + 1} title={cleanHeading(section.heading)} headingId={section.id}>
            <p class="text-body text-foreground-secondary">{section.body}</p>
          </LegalSection>
        {/each}
      </article>

      <p class="border-t border-border pt-6 text-body text-foreground-secondary">
        {copy.outroPrompt}
        <a
          href={publicHref("/contact")}
          class="text-primary underline underline-offset-2 hover:text-primary-hover"
        >
          {copy.outroLink}</a
        >.
      </p>
    </div>
  </div>
</Page>
