<script lang="ts">
  import type { QuranData } from "#lib/data/quran-data.js";
  import type { SearchCopy } from "#lib/i18n/search-copy.js";
  import { surahHrefFor } from "#lib/search/page/navigate.js";
  import type { SurahSuggestion } from "#lib/search/page/types.js";

  let {
    copy,
    suggestions,
    quranData,
    sourceId,
  }: {
    copy: SearchCopy;
    suggestions: readonly SurahSuggestion[];
    quranData: QuranData | null;
    sourceId: string | null;
  } = $props();

  const hrefFor = (num: number): string | null =>
    quranData && sourceId !== null ? surahHrefFor(sourceId, quranData, num) : null;
</script>

{#if suggestions.length > 0}
  <section aria-label={copy.sectionSurahs} class="flex flex-col gap-1.5">
    <h2 class="text-[14.5px] font-medium text-foreground">{copy.sectionSurahs}</h2>
    <ul class="flex flex-wrap gap-1.5">
      {#each suggestions as suggestion (suggestion.num)}
        {@const href = hrefFor(suggestion.num)}
        <li>
          {#if href !== null}
            <a
              href={href}
              class="flex items-baseline gap-1.5 rounded-pill border border-border-strong bg-surface px-3 py-1.5 text-[12.5px] text-foreground-secondary transition-colors hover:border-border hover:text-foreground"
            >
              <span class="truncate">{suggestion.num}. {suggestion.transliteration}</span>
              <span lang="ar" dir="rtl" class="font-arabic text-muted-foreground">{suggestion.arabic}</span>
            </a>
          {:else}
            <span
              class="flex items-baseline gap-1.5 rounded-pill border border-border-strong bg-surface px-3 py-1.5 text-[12.5px] text-muted-foreground"
            >
              <span class="truncate">{suggestion.num}. {suggestion.transliteration}</span>
            </span>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}
