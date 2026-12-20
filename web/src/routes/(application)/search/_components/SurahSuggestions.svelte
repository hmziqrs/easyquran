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
  <section aria-label={copy.sectionSurahs} class="flex flex-col gap-3">
    <h2 class="text-sm font-medium text-muted-foreground">{copy.sectionSurahs}</h2>
    <ul class="flex flex-wrap gap-2">
      {#each suggestions as suggestion (suggestion.num)}
        {const href = $derived(hrefFor(suggestion.num))}
        <li>
          {#if href !== null}
            <a
              href={href}
              class="flex items-baseline gap-2 rounded-pill border border-border px-4 py-2 text-sm text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground"
            >
              <span class="truncate">{suggestion.num}. {suggestion.transliteration}</span>
              <span lang="ar" dir="rtl" class="text-muted-foreground" style="font-family: var(--font-arabic)">{suggestion.arabic}</span>
            </a>
          {:else}
            <span
              class="flex items-baseline gap-2 rounded-pill border border-border px-4 py-2 text-sm text-muted-foreground"
            >
              <span class="truncate">{suggestion.num}. {suggestion.transliteration}</span>
            </span>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}
