<script lang="ts">
  import type { QuranData } from "#lib/data/quran-data.js";
  import HighlightedArabic from "#lib/components/text/HighlightedArabic.svelte";
  import HighlightedText from "#lib/components/text/HighlightedText.svelte";
  import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
  import { ayahHrefFor, openVerse } from "#lib/search/page/navigate.js";
  import type { SectionHit, SectionState } from "#lib/search/page/types.js";

  let {
    hit,
    section,
    quranData,
  }: {
    hit: SectionHit;
    section: SectionState;
    quranData: QuranData | null;
  } = $props();

  const surah = $derived(quranData?.surahByNum(hit.surah) ?? null);
  const href = $derived(quranData ? ayahHrefFor(section.id, quranData, hit.surah, hit.ayah) : null);
  const label = $derived(
    surah ? `${surah.name} ${hit.surah}:${hit.ayah}` : `${hit.surah}:${hit.ayah}`,
  );
  const direction = $derived(TRANSLATION_CATALOGUE_BY_ID.get(section.id)?.direction ?? "ltr");

  function opened(): void {
    openVerse(hit.surah)();
  }
</script>

<div class="flex flex-col gap-2 px-4 py-4 sm:px-6">
  {#if href !== null}
    <a
      href={href}
      onclick={opened}
      class="w-fit text-xs font-medium text-brand-ink underline-offset-4 transition-colors hover:underline"
    >
      {label}
    </a>
  {:else}
    <span class="w-fit text-xs font-medium text-muted-foreground">{label}</span>
  {/if}

  {#if hit.text.length > 0}
    {#if section.kind === "arabic"}
      <HighlightedArabic text={hit.text} highlights={hit.highlights} class="max-w-[62ch]" />
    {:else}
      <HighlightedText
        text={hit.text}
        highlights={hit.highlights}
        dir={direction}
        class="text-body text-foreground-secondary"
      />
    {/if}
  {/if}
</div>
