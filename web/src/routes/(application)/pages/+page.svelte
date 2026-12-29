<script lang="ts">
  import { groupBy } from "es-toolkit";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import { Icon, Seo } from "#lib/components/index.js";
  import { globalPagePathFor, resumeCtxFor } from "#lib/data/quran.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import { readerCanonicalEntryPath } from "#lib/i18n/seo.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import type { PageIndexRow } from "./page-rows";
  import ReaderShell from "#src/routes/(application)/_reader/ReaderShell.svelte";
  import IndexTabs from "#src/routes/(application)/_reader/IndexTabs.svelte";
  import { reader } from "#lib/stores/reader.svelte.js";

  let { data } = $props();

  const ctx = $derived(resumeCtxFor(reader.lastRead, { kind: "arabic" }));
  const copy = getReaderUiCopy();

  const seoTitle = $derived(copy.seo.pagesIndexTitle);
  const seoDescription = $derived(copy.seo.pagesIndexDescription);

  function pageHref(n: number): `/${string}` {
    return readerHrefFor(copy.locale, globalPagePathFor(ctx, n));
  }

  function surahNames(page: PageIndexRow): string {
    return page.surahs.map((surah) => surah.name).join(" · ");
  }

  function pageMeta(page: PageIndexRow): string {
    let out = `${copy.range.item("page", page.index)} · ${surahNames(page)} · ${page.first} – ${page.last}`;
    if (page.sajdas.length > 0) {
      const refs = page.sajdas.map((sajda) => `${sajda.surah}:${sajda.ayah}`).join(", ");
      out += ` · ${copy.index.sajda} ${refs}`;
    }
    return out;
  }

  function leadSurah(page: PageIndexRow): PageIndexRow["surahs"][number] | undefined {
    const opening = page.surahStarts[0];
    return page.surahs.find((surah) => surah.num === opening) ?? page.surahs[0];
  }

  const sections = $derived(
    Object.entries(groupBy(data.rows, (row) => row.juz))
      .map(([juz, pages]) => ({ juz: Number(juz), pages }))
      .sort((a, b) => a.juz - b.juz),
  );

  function sajdaChipLabel(page: PageIndexRow): string {
    if (page.sajdas.length === 1) {
      const sajda = page.sajdas[0];
      if (sajda) {
        return `${copy.index.sajda} ${sajda.surah}:${sajda.ayah}`;
      }
    }
    return copy.index.sajdaCount(page.sajdas.length);
  }
</script>

<Seo
  path={readerCanonicalEntryPath("pages-index")}
  title={seoTitle}
  description={seoDescription}
  includeTextVariants={false}
/>

<ReaderShell textTools={false}>
  {#snippet header()}
    <h1 class="sr-only">{copy.index.pagesTitle}</h1>
    <IndexTabs active="pages" />
  {/snippet}

  <div class="flex flex-col gap-12">
    {#each sections as section (section.juz)}
      {const firstPage = $derived(section.pages[0])}
      {const lastPage = $derived(section.pages[section.pages.length - 1])}
      <section aria-labelledby={`juz-${section.juz}`} class="flex flex-col gap-4">
        <div class="flex items-baseline justify-between gap-4">
          <h2 id={`juz-${section.juz}`} class="text-sm font-medium text-muted-foreground">
            {copy.range.item("juz", section.juz)}
          </h2>
          {#if firstPage && lastPage}
            <span class="text-xs text-muted-foreground tabular-nums">
              {copy.range.item("page", firstPage.index)}–{lastPage.index}
            </span>
          {/if}
        </div>

        <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {#each section.pages as page (page.index)}
            {const opens = $derived(page.surahStarts.length > 0)}
            {const lead = $derived(leadSurah(page))}
            <li>
              <OutlineCard
                href={publicHref(pageHref(page.index))}
                data-session-origin="index"
                data-sveltekit-preload-data="hover"
                title={pageMeta(page)}
                aria-label={pageMeta(page)}
                class="group h-full gap-4"
              >
                <div class="flex items-center justify-between gap-3">
                  <span
                    class={[
                      "flex size-9 shrink-0 items-center justify-center rounded-control text-sm font-medium tabular-nums",
                      opens
                        ? "bg-brand/10 text-brand-ink dark:bg-brand/20"
                        : "border border-border text-foreground",
                    ]}
                  >
                    {page.index}
                  </span>
                  {#if lead}
                    <span
                      lang="ar"
                      dir="rtl"
                      class="shrink-0 text-xl text-muted-foreground transition-colors group-hover:text-foreground"
                      style="font-family: var(--font-arabic)"
                    >
                      {lead.arabic}
                    </span>
                  {/if}
                </div>

                <div class="flex flex-col gap-1">
                  <span class="truncate text-base font-medium text-foreground">
                    {surahNames(page)}
                  </span>
                  <span class="flex items-center gap-2 text-sm text-muted-foreground tabular-nums">
                    <span>{page.first} – {page.last}</span>
                    {#if page.sajdas.length > 0}
                      <span
                        data-sajda
                        class="inline-flex items-center gap-1 rounded-pill bg-brand/10 px-2 py-1 text-xs font-medium text-brand-ink dark:bg-brand/20"
                      >
                        <Icon name="moon" size={11} />
                        {sajdaChipLabel(page)}
                      </span>
                    {/if}
                  </span>
                </div>
              </OutlineCard>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>
</ReaderShell>
