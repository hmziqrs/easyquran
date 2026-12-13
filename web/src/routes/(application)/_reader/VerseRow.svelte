<script lang="ts">
  import { onMount, type Component } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import { page } from "$app/state";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { QuranScript, type QuranScript as QuranScriptValue } from "#lib/data/quran-types.js";
  import { parseTajweedSegments, tajweedRuleColor } from "#lib/quran/view/tajweed.js";
  import {
    parseTransliterationSegments,
    stripTransliterationMarkup,
  } from "#lib/quran/text-marks.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import { translationIdFromSegments } from "#lib/data/quran.js";
  import { TRANSLATION_BY_ID } from "#lib/data/translations.js";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import {
    reader_translation_empty_verse,
    reader_transliteration_legend,
  } from "#lib/i18n/m/reader.js";
  import type { StackedTranslation, TranslationDirection } from "#lib/data/quran-types.js";
  import { WORD_SOURCES } from "#lib/quran/words/registry.js";
  import { wordSourceFor } from "#lib/quran/words/gate.js";
  import type { WordSource } from "#lib/quran/words/types.js";
  import StackedLanes from "./StackedLanes.svelte";
  import AyahOrnament from "./AyahOrnament.svelte";
  import IndoPakAyah from "./IndoPakAyah.svelte";

  let {
    text,
    n,
    vKey,
    isTranslation,
    translationLang,
    translationDirection,
    translationName,
    pending = false,
    arabicPending = false,
    leadId,
    script = QuranScript.Uthmani,
    stacked = [],
    stackedPending = [],
    stackedErrored = [],
    stackedErrorLabel = "",
    localPage,
    virtualIndex,
    totalAyahs,
    virtualGap = 0,
    measure,
    pageStartLabel,
  }: {
    text: string;
    n: number;
    vKey: string;
    isTranslation?: boolean;
    translationLang?: string;
    translationDirection?: TranslationDirection;
    translationName?: string;
    pending?: boolean;
    arabicPending?: boolean;
    leadId?: string;
    script?: QuranScriptValue;
    stacked?: readonly StackedTranslation[];
    stackedPending?: readonly string[];
    stackedErrored?: readonly string[];
    stackedErrorLabel?: string;
    localPage?: number;
    virtualIndex?: number;
    totalAyahs?: number;
    virtualGap?: number;
    measure?: Attachment<HTMLElement>;
    pageStartLabel?: string;
  } = $props();
  let Tools = $state<Component<{
    text: string;
    vKey: string;
    lanes?: readonly StackedTranslation[];
  }> | null>(null);
  let Words = $state<Component<{ text: string; vKey: string; source: WordSource }> | null>(
    null,
  );
  const wordSource = $derived(wordSourceFor(script, WORD_SOURCES));

  const ayahId = $derived(`ayah-${vKey.replace(":", "-")}`);
  const tajweedSegments = $derived.by(() =>
    script === QuranScript.Tajweed ? parseTajweedSegments(text) : null,
  );
  function segmentKey(segment: { text: string; rule: string | null }, index: number): string {
    return `${index}:${segment.rule ?? "p"}`;
  }
  const isRevealed = $derived(page.url.hash === `#${ayahId}`);
  const translationActive = $derived(
    isTranslation ?? ("lang" in page.params && "translator" in page.params),
  );

  const hasLanes = $derived(
    stacked.length + stackedPending.length + stackedErrored.length > 0,
  );

  const routeTranslationEntry = $derived.by(() => {
    const lang = page.params.lang;
    const translator = page.params.translator;
    if (lang === undefined || translator === undefined) return undefined;
    return TRANSLATION_BY_ID.get(translationIdFromSegments(lang, translator));
  });

  // why: an empty verse in an RTL translation flips its marker to the wrong side under dir="auto".
  const flowDirection = $derived(routeTranslationEntry?.direction ?? translationDirection ?? "auto");

  const mainEmpty = $derived(translationActive && !pending && text.trim() === "");
  const mainTranslit = $derived(
    translationActive && !pending && !mainEmpty && text.includes("<")
      ? parseTransliterationSegments(text)
      : null,
  );

  function verseEmptyNote(who: string): string {
    // SAFETY: paraglide is compiled for exactly the UI locales (en/ar), so
    // getLocale() only ever returns a UiLocale at runtime.
    return reader_translation_empty_verse(
      { translator: who },
      { locale: getLocale() as UiLocale },
    );
  }

  function mainEmptyWho(): string {
    return routeTranslationEntry?.name ?? translationName ?? translationLang ?? page.params.lang ?? "";
  }

  const showsTranslitLegend = $derived(
    mainTranslit !== null || stacked.some((t) => t.text.includes("<")),
  );

  function translitLegend(): string {
    // SAFETY: paraglide is compiled for exactly the UI locales (en/ar), so
    // getLocale() only ever returns a UiLocale at runtime.
    return reader_transliteration_legend(undefined, { locale: getLocale() as UiLocale });
  }

  onMount(() => {
    void import("./VerseTools.svelte")
      .then((module) => {
        Tools = module.default;
      })
      .catch(() => {});
    if (WORD_SOURCES.length === 0) return;
    void import("./VerseWords.svelte")
      .then((module) => {
        Words = module.default;
      })
      .catch(() => {});
  });
</script>

<li
  {@attach measure}
  id={ayahId}
  data-verse-key={vKey}
  data-local-page={localPage}
  data-index={virtualIndex}
  aria-posinset={totalAyahs === undefined ? undefined : n}
  aria-setsize={totalAyahs}
  style:margin-block-start={`${virtualGap}px`}
  class="verse-row group scroll-mt-24 border-b border-reader-divider {isRevealed
    ? 'revealed-ayah'
    : ''} {reader.isReadingMode && translationActive
    ? 'verse-row--translation-flow'
    : ''}"
>
  {#if pageStartLabel}
    <div
      aria-hidden="true"
      class="verse-page-divider flex items-center gap-4 pt-6 text-xs font-medium tabular-nums text-muted-foreground"
    >
      <span class="h-px flex-1 bg-reader-divider"></span>
      <span class="rounded-pill border border-border bg-surface px-3 py-1">{pageStartLabel}</span>
      <span class="h-px flex-1 bg-reader-divider"></span>
    </div>
  {/if}

  <div class="verse-body relative pt-16 pb-6">
    {#if translationActive}
      <span
        lang={translationLang ?? page.params.lang}
        dir={flowDirection}
        class="verse-text verse-text--translation leading-[1.85] text-translation-foreground"
      >
        {#if pending}<span class="flow-pending" aria-hidden="true"></span>
        {:else if mainEmpty}
          <span class="verse-missing">{verseEmptyNote(mainEmptyWho())}</span>
        {:else if mainTranslit}
          {#each mainTranslit as segment, index (index)}
            {#if segment.underline}<u class="translit-long">{segment.text}</u>
            {:else if segment.strong}<b class="translit-assimilated">{segment.text}</b>
            {:else}{segment.text}{/if}
          {/each}
        {:else}{text}{/if}<span
          class="ayah-marker translation-marker"
          data-verse-anchor={vKey}>{n}</span
        >
      </span>
    {:else}
      <span
        dir="rtl"
        lang="ar"
        class="verse-text font-arabic leading-[2.15] text-quran-foreground"
        class:indopak={script === QuranScript.IndoPak}
        style="font-size:var(--reader-arabic-size, 33px)"
      >
        {#if arabicPending}<span class="arabic-pending" aria-hidden="true"></span>{:else if tajweedSegments}
          {#each tajweedSegments as segment, index (segmentKey(segment, index))}
            {#if segment.rule}
              <span class="tajweed-run" style:color={tajweedRuleColor(segment.rule)}>{segment.text}</span
              >
            {:else}
              {segment.text}
            {/if}
          {/each}
        {:else if script === QuranScript.IndoPak}
          <IndoPakAyah {text} {n} {vKey} />
        {:else if Words !== null && wordSource !== undefined}
          <Words {text} {vKey} source={wordSource} />
        {:else}
          {text}
        {/if}{#if script !== QuranScript.IndoPak || arabicPending}<AyahOrnament {vKey} {n} />{/if}
      </span>
    {/if}

    {#if reader.isVerseMode && hasLanes}
      <StackedLanes {stacked} {stackedPending} {stackedErrored} errorLabel={stackedErrorLabel} {leadId} />
    {/if}

    {#if showsTranslitLegend}
      <p class="translit-legend mt-2 text-xs text-muted-foreground">{translitLegend()}</p>
    {/if}

    {#if Tools}
      <Tools text={stripTransliterationMarkup(text)} {vKey} lanes={stacked} />
    {/if}
  </div>
</li>

<style>
  .verse-text {
    display: block;
    text-align: start;
  }

  .tajweed-run {
    text-decoration: none;
  }

  .verse-row .verse-text {
    font-family: var(--reader-arabic-family, var(--font-arabic));
  }

  .verse-row .verse-text.indopak {
    font-family: "IndoPak Reader Compat";
  }

  .verse-row .verse-text--translation {
    font-family: var(--reader-translation-family, var(--font-sans));
    text-align: start;
  }

  .verse-row .translation-marker {
    font-family: var(--reader-translation-family, var(--font-sans));
  }

  :global([data-reader-mode="reading"]) .verse-page-divider {
    display: none;
  }

  :global([data-reader-mode="reading"]) .verse-body {
    display: contents;
  }

  :global([data-reader-mode="reading"] [data-source-kind="arabic"]) .verse-row {
    display: inline;
    padding: 0;
    border: 0;
    background: transparent;
  }

  :global([data-reader-mode="reading"] [data-source-kind="arabic"]) .verse-text {
    display: inline;
  }

  :global([data-reader-mode="reading"] [data-source-kind="translation"]) .verse-row {
    display: inline;
    padding: 0;
    border: 0;
    background: transparent;
  }

  :global([data-reader-mode="reading"] [data-source-kind="translation"]) .verse-text {
    display: inline;
  }

  :global([data-reader-mode="reading"] [data-source-kind="translation"]) .translation-marker {
    margin-inline-end: 0.55em;
  }

  .verse-missing {
    color: var(--muted-foreground);
    display: inline-block;
    font-family: "Onest Variable", "Onest", "Noto Naskh Arabic", system-ui, sans-serif;
    font-size: 0.9em;
    font-style: italic;
    padding-block: 0.25rem;
  }

  .translit-long {
    text-decoration: underline;
    text-decoration-thickness: 1px;
    text-underline-offset: 3px;
  }

  .translit-assimilated {
    font-weight: 600;
  }

  .verse-text--translation {
    font-size: var(--reader-translation-size, 1.0625rem);
  }

  .verse-text--translation:dir(rtl) {
    font-family: "Noto Naskh Arabic", var(--font-arabic-ui);
    font-size: calc(var(--reader-translation-size, 1.0625rem) * 1.2);
    line-height: 2.05;
  }

  .arabic-pending {
    background: var(--background-subtle);
    border-radius: var(--radius-control);
    display: inline-block;
    height: 1.1em;
    vertical-align: middle;
    width: min(26rem, 70%);
  }

  .flow-pending {
    background: var(--background-subtle);
    border-radius: var(--radius-control);
    display: inline-block;
    height: 0.9em;
    vertical-align: middle;
    width: min(18rem, 60%);
  }

</style>
