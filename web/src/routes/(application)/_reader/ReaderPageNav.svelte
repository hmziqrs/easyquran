<script lang="ts">
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import { Icon } from "#lib/components/icon/index.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import {
    globalPagePathFor,
    surahPathFor,
    type MushafPageLink,
    type SurahLink,
    type SurahRouteContext,
  } from "#lib/data/quran.js";

  let {
    ctx,
    previousSurah,
    nextSurah,
    degraded = false,
    previousPage = null,
    nextPage = null,
  }: {
    ctx: SurahRouteContext;
    previousSurah: SurahLink | null;
    nextSurah: SurahLink | null;
    degraded?: boolean;
    previousPage?: MushafPageLink | null;
    nextPage?: MushafPageLink | null;
  } = $props();

  const copy = getReaderUiCopy();

  function surahHref(surah: Pick<SurahLink, "slug">): `/${string}` {
    return readerHrefFor(copy.locale, surahPathFor(ctx, surah));
  }

  function pageHref(globalPage: number): `/${string}` {
    return readerHrefFor(copy.locale, globalPagePathFor(ctx, globalPage));
  }
</script>

<nav aria-label={copy.shell.surahNavLabel} class="flex flex-col gap-4 pt-8 pb-4">
  {#if degraded && (previousPage || nextPage)}
    <div class="flex flex-wrap items-center justify-center gap-2 text-xs text-muted-foreground">
      <span>{copy.shell.manualPagesLabel}</span>
      {#if previousPage}
        <a
          href={publicHref(pageHref(previousPage.globalPage))}
          data-sveltekit-preload-data="hover"
          class="rounded-pill border border-border px-3 py-1 transition-colors hover:border-border-strong hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          {copy.range.item("page", previousPage.globalPage)}
        </a>
      {/if}
      {#if nextPage}
        <a
          href={publicHref(pageHref(nextPage.globalPage))}
          data-sveltekit-preload-data="hover"
          class="rounded-pill border border-border px-3 py-1 transition-colors hover:border-border-strong hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          {copy.range.item("page", nextPage.globalPage)}
        </a>
      {/if}
    </div>
  {/if}

  <div class="grid w-full grid-cols-1 gap-4 sm:grid-cols-2">
    {#if previousSurah}
      <OutlineCard
        href={publicHref(surahHref(previousSurah))}
        data-sveltekit-preload-data="hover"
        aria-label="{copy.shell.prevSurahLabel}: {previousSurah.name}"
        class="group flex-row items-center gap-4 p-4 text-start"
      >
        <Icon
          name="arrow-right"
          size={16}
          class="shrink-0 -scale-x-100 text-muted-foreground transition-colors group-hover:text-foreground"
        />
        <span
          dir="ltr"
          class="flex size-10 shrink-0 items-center justify-center rounded-control bg-brand/10 text-sm font-medium text-brand-ink tabular-nums dark:bg-brand/20"
        >
          {previousSurah.num}
        </span>
        <span class="flex min-w-0 flex-1 flex-col gap-1">
          <span class="text-xs text-muted-foreground">{copy.shell.prevSurahLabel}</span>
          <span class="flex min-w-0 items-baseline gap-2">
            <span class="truncate text-sm font-medium text-foreground">{previousSurah.name}</span>
            <span
              dir="rtl"
              lang="ar"
              class="shrink-0 text-base leading-none text-muted-foreground transition-colors group-hover:text-foreground"
              style="font-family: var(--font-arabic)"
            >
              {previousSurah.arabic}
            </span>
          </span>
          <span class="truncate text-xs text-muted-foreground">{previousSurah.meaning}</span>
        </span>
      </OutlineCard>
    {:else}
      <span class="hidden sm:block" aria-hidden="true"></span>
    {/if}

    {#if nextSurah}
      <OutlineCard
        href={publicHref(surahHref(nextSurah))}
        data-sveltekit-preload-data="hover"
        aria-label="{copy.shell.nextSurahLabel}: {nextSurah.name}"
        class="group flex-row items-center justify-end gap-4 p-4 text-end"
      >
        <span class="flex min-w-0 flex-1 flex-col items-end gap-1">
          <span class="text-xs text-muted-foreground">{copy.shell.nextSurahLabel}</span>
          <span class="flex min-w-0 items-baseline justify-end gap-2">
            <span class="truncate text-sm font-medium text-foreground">{nextSurah.name}</span>
            <span
              dir="rtl"
              lang="ar"
              class="shrink-0 text-base leading-none text-muted-foreground transition-colors group-hover:text-foreground"
              style="font-family: var(--font-arabic)"
            >
              {nextSurah.arabic}
            </span>
          </span>
          <span class="truncate text-xs text-muted-foreground">{nextSurah.meaning}</span>
        </span>
        <span
          dir="ltr"
          class="flex size-10 shrink-0 items-center justify-center rounded-control bg-brand/10 text-sm font-medium text-brand-ink tabular-nums dark:bg-brand/20"
        >
          {nextSurah.num}
        </span>
        <Icon
          name="arrow-right"
          size={16}
          class="shrink-0 text-muted-foreground transition-colors group-hover:text-foreground"
        />
      </OutlineCard>
    {/if}
  </div>
</nav>
