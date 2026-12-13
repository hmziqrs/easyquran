<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import {
    reader_commentary_label,
    reader_translation_empty_verse,
  } from "#lib/i18n/m/reader.js";
  import { isTafsirTranslation } from "#lib/quran/text-marks.js";
  import {
    parseTransliterationSegments,
    type TransliterationSegment,
  } from "#lib/quran/text-marks.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import type { StackedTranslation } from "#lib/data/quran-types.js";

  let {
    stacked = [],
    stackedPending = [],
    stackedErrored = [],
    errorLabel = "",
    leadId = undefined,
  }: {
    stacked?: readonly StackedTranslation[];
    stackedPending?: readonly string[];
    stackedErrored?: readonly string[];
    errorLabel?: string;
    leadId?: string;
  } = $props();

  type ExtraRow =
    | { kind: "skeleton"; sourceId: string }
    | { kind: "error"; sourceId: string }
    | { kind: "text"; t: StackedTranslation };
  function extraRowKey(row: ExtraRow): string {
    if (row.kind === "text") return `text-${row.t.sourceId}`;
    return `${row.kind}-${row.sourceId}`;
  }
  function rowSourceId(row: ExtraRow): string {
    return row.kind === "text" ? row.t.sourceId : row.sourceId;
  }
  const order = $derived(stackedTranslations.activeIds);
  function rank(id: string): number {
    if (id === leadId) return -1;
    const i = order.indexOf(id);
    return i === -1 ? order.length : i;
  }
  const extraRows = $derived<ExtraRow[]>(
    [
      ...stackedPending.map((sourceId): ExtraRow => ({ kind: "skeleton", sourceId })),
      ...stackedErrored.map((sourceId): ExtraRow => ({ kind: "error", sourceId })),
      ...stacked.map((t): ExtraRow => ({ kind: "text", t })),
    ].sort((a, b) => rank(rowSourceId(a)) - rank(rowSourceId(b))),
  );
  const wideLanes = new MediaQuery("min-width: 768px");
  const parallel = $derived(
    stackedTranslations.layout === "parallel" && wideLanes.current && extraRows.length > 1,
  );

  function laneCredit(t: StackedTranslation): string {
    const who = t.translator ?? t.name ?? t.language;
    const work = t.name;
    if (!work || work.trim().toLowerCase() === who.trim().toLowerCase()) return who;
    return `${who} (${work})`;
  }

  function verseEmptyNote(who: string): string {
    // SAFETY: paraglide is compiled for exactly the UI locales (en/ar), so
    // getLocale() only ever returns a UiLocale at runtime.
    return reader_translation_empty_verse(
      { translator: who },
      { locale: getLocale() as UiLocale },
    );
  }

  function laneEmpty(t: StackedTranslation): boolean {
    return t.text.trim() === "";
  }

  function laneTranslit(t: StackedTranslation): readonly TransliterationSegment[] | null {
    if (laneEmpty(t) || !t.text.includes("<")) return null;
    return parseTransliterationSegments(t.text);
  }

  function commentaryWord(): string {
    // SAFETY: paraglide is compiled for exactly the UI locales (en/ar), so
    // getLocale() only ever returns a UiLocale at runtime.
    return reader_commentary_label(undefined, { locale: getLocale() as UiLocale });
  }
</script>

<div
  class="verse-lanes"
  class:verse-lanes--parallel={parallel}
  style:--lane-count={extraRows.length}
  data-lanes-layout={parallel ? "parallel" : "stacked"}
>
  {#each extraRows as row (extraRowKey(row))}
    {#if row.kind === "skeleton"}
      <div
        class="verse-extra verse-extra--skeleton"
        aria-hidden="true"
        style:--lane-scale={stackedTranslations.laneScale(rowSourceId(row))}
      >
        <span class="verse-lane-skeleton"></span>
      </div>
    {:else if row.kind === "error"}
      <span
        class="verse-extra verse-extra--error"
        style:--lane-scale={stackedTranslations.laneScale(rowSourceId(row))}>{errorLabel}</span
      >
    {:else}
      {@const tafsir = isTafsirTranslation(row.t.sourceId)}
      {@const translit = laneTranslit(row.t)}
      <span
        class="verse-extra"
        class:verse-extra--tafsir={tafsir}
        dir={row.t.direction}
        lang={row.t.languageCode}
        style:--lane-scale={stackedTranslations.laneScale(row.t.sourceId)}
      >
        {#if laneEmpty(row.t)}
          <span class="verse-missing">{verseEmptyNote(row.t.name ?? row.t.language)}</span>
        {:else if translit}
          {#each translit as segment, index (index)}
            {#if segment.underline}<u class="translit-long">{segment.text}</u>
            {:else if segment.strong}<b class="translit-assimilated">{segment.text}</b>
            {:else}{segment.text}{/if}
          {/each}
        {:else}{row.t.text}{/if}
        <span class="verse-extra-credit" dir={row.t.direction}>— <bdi>{laneCredit(row.t)}{#if tafsir} ({commentaryWord()}){/if}</bdi></span>
      </span>
    {/if}
  {/each}
</div>

<style>
  .verse-lanes {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-top: 12px;
  }

  .verse-extra {
    border-end-end-radius: var(--radius-control);
    border-inline-start: 2px solid var(--primary);
    border-start-end-radius: var(--radius-control);
    color: var(--foreground);
    display: block;
    font-family: var(--reader-translation-family, var(--font-sans));
    font-size: calc(var(--reader-translation-size, 1.0625rem) * var(--lane-scale, 1));
    line-height: 1.75;
    max-width: 72ch;
    padding-inline: 16px 12px;
    text-align: start;
    text-wrap: pretty;
  }

  .verse-extra:dir(rtl) {
    font-family: "Noto Naskh Arabic", var(--font-arabic-ui);
    font-size: calc(var(--reader-translation-size, 1.0625rem) * 1.2 * var(--lane-scale, 1));
    line-height: 2.05;
    margin-left: auto;
  }

  .verse-lanes--parallel {
    align-items: start;
    column-gap: 24px;
    display: grid;
    grid-template-columns: repeat(var(--lane-count, 1), minmax(0, 1fr));
    row-gap: 12px;
  }

  .verse-lanes--parallel .verse-extra {
    max-width: none;
  }

  .verse-extra-credit {
    color: var(--muted-foreground);
    display: block;
    font-family: var(--font-sans);
    font-size: var(--text-xs);
    font-weight: 400;
    line-height: var(--text-xs--line-height);
    margin-top: 4px;
  }

  .verse-extra--error {
    color: var(--muted-foreground);
    font-size: var(--text-sm);
  }

  .verse-extra--tafsir {
    background: var(--surface);
    border: 1px solid var(--border);
    border-inline-start: 2px solid var(--foreground-secondary);
    padding-block: 12px;
  }

  .verse-missing {
    color: var(--muted-foreground);
    display: inline-block;
    font-family: var(--font-sans);
    font-size: 0.9em;
    font-style: italic;
    padding-block: 0.25rem;
  }

  .verse-lane-skeleton {
    background: var(--background-subtle);
    border-radius: var(--radius-control);
    display: block;
    height: 1.2rem;
    width: min(24rem, 70%);
  }
</style>
