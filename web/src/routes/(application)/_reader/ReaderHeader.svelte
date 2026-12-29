<script lang="ts">
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import type { SurahLocalPageData } from "#lib/data/quran.js";
  import { ReadingTextPicker } from "#lib/components/translation/index.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import type { ReadingText } from "#lib/stores/reading-text.svelte.js";
  import { AUDIO_ENABLED } from "#lib/audio/catalogue.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { getSearchCopy } from "#lib/i18n/search-copy.js";
  import { surahSummary } from "./surah-label";

  let {
    initial,
    clientMounted,
    routeTranslationName = null,
    readingText,
    readingFlowName,
    onReadArabic,
    onReadTranslation,
    onPickTranslation,
  }: {
    initial: SurahLocalPageData;
    clientMounted: boolean;
    routeTranslationName?: string | null;
    readingText: ReadingText;
    readingFlowName: string | null;
    onReadArabic: () => void;
    onReadTranslation: () => void;
    onPickTranslation: () => void;
  } = $props();

  const copy = getReaderUiCopy();
  const searchCopy = getSearchCopy();
</script>

<div class="flex flex-wrap items-center gap-4 border-b border-reader-divider py-6">
  <span
    aria-hidden="true"
    class="flex size-10 flex-none items-center justify-center rounded-control bg-brand/10 text-sm font-medium text-brand-ink tabular-nums dark:bg-brand/20"
  >
    {initial.surah.num}
  </span>
  <div class="flex min-w-0 flex-1 flex-col gap-1">
    <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
      <h1 class="text-xl font-medium text-foreground sm:text-section">
        <span class="sr-only">{initial.surah.num}. </span>{initial.surah.name}
      </h1>
      <span dir="rtl" lang="ar" class="text-section text-foreground-secondary sm:text-headline" style="font-family: var(--font-arabic)">
        {initial.surah.arabic}
      </span>
    </div>
    <div class="flex flex-wrap items-center gap-2 text-sm text-muted-foreground">
      <span>{surahSummary(copy, searchCopy, initial.surah)}</span>
      {#if routeTranslationName}
        <Tag tone="brand" marker class="min-w-0 max-w-full"><span class="truncate">{routeTranslationName}</span></Tag>
      {/if}
    </div>
  </div>

  {#if AUDIO_ENABLED || (clientMounted && reader.isReadingMode)}
    <div class="flex w-full flex-wrap items-center gap-2 sm:ms-auto sm:w-auto sm:flex-nowrap">
      {#if AUDIO_ENABLED}
        {#await import("#lib/components/audio/AudioSurahAction.svelte") then surahAudio}
          <surahAudio.default surah={initial.surah.num} ayahCount={initial.surah.ayahCount} />
        {/await}
      {/if}

      {#if clientMounted && reader.isReadingMode}
        <ReadingTextPicker
          class="sm:w-auto"
          flowing={readingText}
          translationName={readingText === "translation" ? readingFlowName : null}
          onArabic={onReadArabic}
          onTranslation={readingText === "translation" ? onPickTranslation : onReadTranslation}
          onOpen={onPickTranslation}
        />
      {/if}
    </div>
  {/if}
</div>
