<script lang="ts">
  import type { Snippet } from "svelte";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import { reader_word_meaning } from "#lib/i18n/m/reader.js";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import { lexicalTokens } from "#lib/quran/words/align.js";
  import { loadWordTable, lookupWord } from "#lib/quran/words/engine.js";
  import { ALIGNED_READER_SOURCES, meaningTableSource } from "#lib/quran/words/meaning-sources.js";
  import type { WordEntry, WordKey, WordSource } from "#lib/quran/words/types.js";
  import { verseMeanings } from "#lib/quran/words/verse-meanings.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { wordByWord } from "#lib/stores/word-by-word.svelte.js";
  import VerseWords from "./VerseWords.svelte";

  let {
    text,
    vKey,
    source,
  }: {
    text: string;
    vKey: string;
    source: WordSource;
  } = $props();

  const surah = $derived(Number(vKey.split(":")[0]));
  const ayah = $derived(Number(vKey.split(":")[1]));
  const meaningSource = $derived.by(() => {
    const readerSource = ALIGNED_READER_SOURCES.find((id) => id === reader.arabicScript);
    if (!wordByWord.on || readerSource === undefined || wordByWord.source === undefined) return undefined;
    return meaningTableSource(wordByWord.source, readerSource);
  });
  const tableId = $derived(meaningSource === undefined ? "" : `${meaningSource.id}:${surah}`);

  let loaded = $state.raw<{ id: string; table: ReadonlyMap<WordKey, WordEntry> } | null>(null);

  $effect(() => {
    const wanted = meaningSource;
    const id = tableId;
    if (wanted === undefined) return;
    void loadWordTable(wanted, surah).then(
      (table) => {
        loaded = { id, table };
      },
      () => {},
    );
  });

  const meanings = $derived.by(() => {
    if (loaded === null || loaded.id !== tableId) return undefined;
    const table = loaded.table;
    return verseMeanings(lexicalTokens(text), (word) => lookupWord(table, { surah, ayah, word }));
  });
</script>

{#snippet gloss(token: Snippet, word: number)}
  <span class="word-cell"
    >{@render token()}<span class="word-gloss" lang={meaningSource?.meaningLanguage} dir={meaningSource?.meaningDirection}
      >{meanings?.get(word) ?? ""}</span
    ></span
  >
{/snippet}

{#snippet meaning(word: number)}
  {#if meanings?.get(word)}
    <dt>{reader_word_meaning(undefined, { locale: getLocale() as UiLocale })}</dt>
    <dd lang={meaningSource?.meaningLanguage} dir={meaningSource?.meaningDirection}>{meanings.get(word)}</dd>
  {/if}
{/snippet}

<VerseWords
  {text}
  {vKey}
  {source}
  wrap={meaningSource !== undefined && reader.isVerseMode ? gloss : undefined}
  details={meaning}
/>

<style>
  :global(.word-cell) {
    display: inline-flex;
    flex-direction: column;
    align-items: center;
    vertical-align: top;
    max-width: 100%;
    margin-inline-end: 0.25em;
  }

  .word-gloss {
    color: var(--muted-foreground);
    font-family: var(--font-sans);
    font-size: max(0.75rem, 0.38em);
    line-height: 1.5;
    max-width: 9em;
    min-height: 1.5em;
    overflow-wrap: anywhere;
    text-align: center;
  }
</style>
