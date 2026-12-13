<script lang="ts">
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

<nav aria-label={copy.shell.surahNavLabel} class="flex flex-col gap-3">
  {#if degraded && (previousPage || nextPage)}
    <div class="flex flex-wrap items-center justify-center gap-2 text-xs text-muted-foreground">
      <span>{copy.shell.manualPagesLabel}</span>
      {#if previousPage}
        <a
          href={publicHref(pageHref(previousPage.globalPage))}
          data-sveltekit-preload-data="hover"
          class="rounded-pill border border-border px-3 py-1 transition-colors hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          {copy.range.item("page", previousPage.globalPage)}
        </a>
      {/if}
      {#if nextPage}
        <a
          href={publicHref(pageHref(nextPage.globalPage))}
          data-sveltekit-preload-data="hover"
          class="rounded-pill border border-border px-3 py-1 transition-colors hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          {copy.range.item("page", nextPage.globalPage)}
        </a>
      {/if}
    </div>
  {/if}

  <div class="mx-[calc(50%_-_50vw)] border-t border-border bg-surface px-6 py-8">
    <div class="mx-auto grid w-full max-w-[42rem] gap-4 sm:grid-cols-2">
      {#if previousSurah}
        <a
          href={publicHref(surahHref(previousSurah))}
          data-sveltekit-preload-data="hover"
          aria-label="{copy.shell.prevSurahLabel}: {previousSurah.name}"
          title="{copy.shell.prevSurahLabel}: {previousSurah.name}"
          class="group flex min-w-0 items-center gap-3 rounded-card border border-border bg-background p-4 text-start transition-colors hover:border-border-strong hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring active:translate-y-px"
        >
          <Icon
            name="arrow-right"
            size={16}
            class="flex-none -scale-x-100 text-muted-foreground transition-colors group-hover:text-foreground rtl:scale-x-100"
          />
          <span
            dir="ltr"
            class="flex size-8 flex-none items-center justify-center rounded-control bg-brand/10 text-xs font-medium text-brand-ink tabular-nums dark:bg-brand/20"
          >
            {previousSurah.num}
          </span>
          <span class="flex min-w-0 flex-1 flex-col gap-1">
            <span class="flex min-w-0 items-baseline gap-2">
              <span class="truncate text-sm font-medium text-foreground"
                >{previousSurah.name}</span
              >
              <span class="truncate font-arabic text-base leading-none text-foreground-secondary"
                >{previousSurah.arabic}</span
              >
            </span>
            <span class="truncate text-xs text-muted-foreground">{previousSurah.meaning}</span>
          </span>
        </a>
      {:else}
        <span></span>
      {/if}
      {#if nextSurah}
        <a
          href={publicHref(surahHref(nextSurah))}
          data-sveltekit-preload-data="hover"
          aria-label="{copy.shell.nextSurahLabel}: {nextSurah.name}"
          title="{copy.shell.nextSurahLabel}: {nextSurah.name}"
          class="group flex min-w-0 items-center justify-end gap-3 rounded-card bg-primary p-4 text-end transition-colors hover:bg-primary-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring active:translate-y-px"
        >
          <span class="flex min-w-0 flex-1 flex-col gap-1">
            <span class="flex min-w-0 items-baseline justify-end gap-2">
              <span class="truncate text-sm font-medium text-primary-foreground"
                >{nextSurah.name}</span
              >
              <span class="truncate font-arabic text-base leading-none text-primary-foreground/85"
                >{nextSurah.arabic}</span
              >
            </span>
            <span class="truncate text-xs text-primary-foreground/75"
              >{nextSurah.meaning}</span
            >
          </span>
          <span
            dir="ltr"
            class="flex size-8 flex-none items-center justify-center rounded-control bg-primary-foreground/15 text-xs font-medium text-primary-foreground tabular-nums"
          >
            {nextSurah.num}
          </span>
          <Icon
            name="arrow-right"
            size={16}
            class="flex-none text-primary-foreground/85 transition-colors group-hover:text-primary-foreground rtl:-scale-x-100"
          />
        </a>
      {/if}
    </div>
  </div>
</nav>
