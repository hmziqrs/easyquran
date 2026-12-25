<script lang="ts">
  import { hasFootnotes } from "#lib/data/footnotes.js";
  import { parseTranslationSegments } from "#lib/quran/text-marks.js";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import { reader_footnote_label, reader_footnote_notes } from "#lib/i18n/m/reader.js";
  import { loadSurahNotes, surahNotes } from "./footnote-notes.svelte.js";
  import FootnoteRef from "./FootnoteRef.svelte";

  let { text, sourceId, vKey }: { text: string; sourceId?: string; vKey: string } = $props();

  const segments = $derived(parseTranslationSegments(text, sourceId));
  const msg = $derived({ locale: getLocale() as UiLocale });
  const surah = $derived(Number(vKey.split(":")[0]));
  const ayah = $derived(Number(vKey.split(":")[1]));
  const noted = $derived(sourceId !== undefined && hasFootnotes(sourceId) ? sourceId : null);
  const notes = $derived(noted === null ? undefined : surahNotes(noted, surah)?.get(ayah));
  const known = $derived(noted !== null && surahNotes(noted, surah) !== undefined);
  const looseMarkers = $derived.by(() => {
    const anchored = new Set(segments.map((segment) => segment.note));
    return [...(notes?.keys() ?? [])].filter((marker) => !anchored.has(marker));
  });

  $effect(() => {
    if (noted !== null) void loadSurahNotes(noted, surah).catch(() => {});
  });

  function available(marker: string): boolean {
    return !known || notes?.has(marker) === true;
  }
</script>

{#each segments as segment, index (index)}{#if segment.note !== null}{#if noted !== null && available(segment.note)}<FootnoteRef
        label={segment.text}
        title={reader_footnote_label({ number: segment.text }, msg)}
        markers={[segment.note]}
        sourceId={noted}
        {surah}
        {ayah}
      />{/if}{:else if segment.underline}<u class={["translit-long", segment.italic && "italic"]}
      >{segment.text}</u
    >{:else if segment.strong}<b class="translit-assimilated">{segment.text}</b>{:else if segment.sup}<sup
      >{segment.text}</sup
    >{:else if segment.italic}<i>{segment.text}</i>{:else}{segment.text}{/if}{/each}{#if noted !== null && looseMarkers.length > 0}<FootnoteRef
    label={reader_footnote_notes(undefined, msg)}
    title={reader_footnote_notes(undefined, msg)}
    markers={looseMarkers}
    sourceId={noted}
    {surah}
    {ayah}
  />{/if}

<style>
  .translit-long {
    text-decoration: underline;
    text-decoration-thickness: 1px;
    text-underline-offset: 3px;
  }

  .translit-assimilated {
    font-weight: var(--font-weight-semibold);
  }
</style>
