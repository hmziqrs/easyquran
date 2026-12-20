<script lang="ts">
  import { Tooltip, TooltipContent, TooltipTrigger, TooltipProvider } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { parseKey, toArabicDigits, toEasternDigits } from "#lib/data/quran.js";
  import type { CatalogEntry, Place, SajdaEntry } from "#lib/data/quran-types.js";
  import { peekQuranData } from "#lib/data/quran-data-client.js";
  import { positionForGlobal, type ReaderPositionState } from "#lib/data/mushaf-divisions.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { getSearchCopy } from "#lib/i18n/search-copy.js";
  import { positionLabel } from "./position-label";

  let {
    vKey,
    n,
    digits = "arabic",
  }: {
    vKey: string;
    n: number;
    digits?: "arabic" | "urdu";
  } = $props();

  const numerals = $derived(digits === "urdu" ? toEasternDigits(n) : toArabicDigits(n));

  const copy = getReaderUiCopy();
  const searchCopy = getSearchCopy();

  interface OrnamentMeta {
    entry: CatalogEntry;
    position: ReaderPositionState;
    sajda: SajdaEntry | undefined;
  }

  function meta(): OrnamentMeta | null {
    const data = peekQuranData();
    if (!data) return null;
    const { num: surah, n: ayah } = parseKey(vKey);
    const entry = data.surahByNum(surah);
    const global = data.globalIndexOf(surah, ayah);
    if (!entry || !global) return null;
    return {
      entry,
      position: positionForGlobal(data, global),
      sajda: data.sajdaAt(surah, ayah),
    };
  }

  function placeLabel(place: Place): string {
    if (place === "medinan") return searchCopy.navPlaceMedinan;
    return searchCopy.navPlaceMeccan;
  }

  function sajdaLabel(kind: SajdaEntry["kind"]): string {
    if (kind === "obligatory") return searchCopy.navSajdaObligatory;
    return searchCopy.navSajdaRecommended;
  }
</script>

<TooltipProvider delayDuration={300}>
  <Tooltip>
  <TooltipTrigger>
    {#snippet child({ props })}
      <span
        {...props}
        tabindex="-1"
        class="ayah-ornament cursor-help"
        data-verse-anchor={vKey}
        lang={digits === "urdu" ? "ur" : undefined}
      >&#x06DD;{numerals}</span>
    {/snippet}
  </TooltipTrigger>
  <TooltipContent
    side="top"
    arrowClasses="bg-popover"
    class="flex-col items-start gap-1 rounded-card border border-border bg-popover px-4 py-3 text-start"
  >
    {#if meta()}
      {const m = $derived(meta())}
      {#if m}
        <span class="flex flex-wrap items-baseline gap-2">
          <span class="text-sm font-medium text-foreground">{m.entry.name}</span>
          <span class="text-xs text-muted-foreground tabular-nums">{vKey}</span>
          <span class="text-xs text-muted-foreground">{m.entry.meaning}</span>
        </span>
        <span class="text-base text-foreground" style="font-family: var(--font-arabic)" lang="ar" dir="rtl"
          >{m.entry.arabic} · {toArabicDigits(m.entry.num)}:{toArabicDigits(n)}</span
        >
        <span class="text-xs text-muted-foreground">
          {placeLabel(m.entry.place)} · {positionLabel(copy, m.position)}
        </span>
        {#if m.sajda}
          <span
            class="mt-1 rounded-pill bg-brand/10 px-2 py-1 text-xs font-medium text-brand-ink dark:bg-brand/20"
          >
            {sajdaLabel(m.sajda.kind)}
          </span>
        {/if}
      {:else}
        <span class="text-xs text-muted-foreground">{vKey}</span>
      {/if}
    {/if}
  </TooltipContent>
  </Tooltip>
</TooltipProvider>
