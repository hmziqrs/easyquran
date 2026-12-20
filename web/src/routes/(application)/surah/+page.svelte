<script lang="ts">
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import { Seo } from "#lib/components/index.js";
  import ReaderPrerenderLinks from "#lib/components/i18n/ReaderPrerenderLinks.svelte";
  import { resumeCtxFor, surahPathFor } from "#lib/data/quran.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import { readerCanonicalEntryPath } from "#lib/i18n/seo.js";
  import { publicHref, type PublicHref } from "#lib/i18n/public-href.js";
  import type { PageData } from "./$types";
  import ReaderShell from "../_reader/ReaderShell.svelte";
  import IndexTabs from "../_reader/IndexTabs.svelte";
  import { reader } from "#lib/stores/reader.svelte.js";

  let { data } = $props();

  function prerenderHrefsOf(
    pageData: PageData & { readerPrerenderHrefs?: PublicHref[] },
  ): PublicHref[] {
    const hrefs = pageData.readerPrerenderHrefs;
    if (hrefs === undefined) {
      throw new Error("[surah] page data is missing readerPrerenderHrefs");
    }
    return hrefs;
  }
  const prerenderHrefs = $derived(prerenderHrefsOf(data));

  const ctx = $derived(resumeCtxFor(reader.lastRead, { kind: "arabic" }));
  const copy = getReaderUiCopy();

  const seoTitle = $derived(copy.seo.surahIndexTitle);
  const seoDescription = $derived(copy.seo.surahIndexDescription);

  function surahHref(slug: string): `/${string}` {
    return readerHrefFor(copy.locale, surahPathFor(ctx, slug));
  }
</script>

<Seo
  path={readerCanonicalEntryPath("surah-index")}
  title={seoTitle}
  description={seoDescription}
  includeTextVariants={false}
/>
<ReaderPrerenderLinks hrefs={prerenderHrefs} />

<ReaderShell textTools={false}>
  {#snippet header()}
    <h1 class="sr-only">{copy.index.surahsTitle}</h1>
    <IndexTabs active="surah" />
  {/snippet}

  <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
    {#each data.surahs as surah (surah.num)}
      <li>
        <OutlineCard
          href={publicHref(surahHref(surah.slug))}
          data-session-origin="index"
          data-sveltekit-preload-data="hover"
          class="group h-full gap-4"
        >
          <div class="flex items-center justify-between gap-3">
            <span
              class="flex size-9 shrink-0 items-center justify-center rounded-control bg-brand/10 text-sm font-medium text-brand-ink tabular-nums dark:bg-brand/20"
            >
              {surah.num}
            </span>
            <span
              dir="rtl"
              lang="ar"
              class="shrink-0 text-xl text-muted-foreground transition-colors group-hover:text-foreground"
              style="font-family: var(--font-arabic)"
            >
              {surah.arabic}
            </span>
          </div>

          <div class="flex flex-col gap-1">
            <span class="truncate text-lg font-medium text-foreground">{surah.name}</span>
            <span class="flex items-center justify-between gap-2 text-sm text-muted-foreground">
              <span class="truncate">{surah.meaning}</span>
              <span class="shrink-0 tabular-nums">{copy.index.ayahCount(surah.ayahCount)}</span>
            </span>
          </div>
        </OutlineCard>
      </li>
    {/each}
  </ul>
</ReaderShell>
