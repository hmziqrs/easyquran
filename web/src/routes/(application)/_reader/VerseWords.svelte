<script lang="ts">
  import type { Snippet } from "svelte";
  import {
    Popover,
    PopoverContent,
    PopoverTrigger,
  } from "@hmziqrs/brand-svelte/ui/popover";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import {
    reader_word_failed,
    reader_word_loading,
    reader_word_missing,
    reader_word_transliteration,
  } from "#lib/i18n/m/reader.js";
  import { getLocale, getTextDirection } from "#lib/paraglide/runtime.js";
  import { loadWordTable, lookupWord } from "#lib/quran/words/engine.js";
  import { sliceWords } from "#lib/quran/words/tokens.js";
  import type { WordEntry, WordKey, WordSource } from "#lib/quran/words/types.js";

  let {
    text,
    vKey,
    source,
    wrap,
    details,
  }: {
    text: string;
    vKey: string;
    source: WordSource;
    wrap?: Snippet<[Snippet, number]>;
    details?: Snippet<[number]>;
  } = $props();

  const surah = $derived(Number(vKey.split(":")[0]));
  const ayah = $derived(Number(vKey.split(":")[1]));
  const slices = $derived(sliceWords(text));

  let table = $state.raw<ReadonlyMap<WordKey, WordEntry> | null>(null);
  let failed = $state(false);
  let requested = false;
  const resolves = $derived(source.resolveWord !== undefined);

  function warm(): void {
    if (resolves || table !== null || requested) return;
    requested = true;
    failed = false;
    void loadWordTable(source, surah).then(
      (loaded) => {
        table = loaded;
      },
      () => {
        failed = true;
        requested = false;
      },
    );
  }

  function locale() {
    return { locale: getLocale() as UiLocale };
  }

  function entryFor(word: number, arabicWord: string): WordEntry | undefined {
    if (source.resolveWord !== undefined) return source.resolveWord(arabicWord);
    if (table === null) return undefined;
    return lookupWord(table, { surah, ayah, word });
  }
</script>

{#snippet token(word: number, arabic: string)}
    <Popover>
      <PopoverTrigger>
        {#snippet child({ props })}
          <button
            type="button"
            {...props}
            class="word-token"
            data-word={`${vKey}:${word}`}
            onpointerdown={warm}
            onfocus={warm}>{arabic}</button
          >
        {/snippet}
      </PopoverTrigger>
      <PopoverContent class="word-popover" align="center" collisionPadding={16} dir={getTextDirection(locale().locale)}>
        {#if !resolves && failed}
          <p class="word-popover__note">{reader_word_failed(undefined, locale())}</p>
        {:else if !resolves && table === null}
          <p class="word-popover__note">{reader_word_loading(undefined, locale())}</p>
        {:else}
          {const entry = $derived(entryFor(word, arabic))}
          {#if entry === undefined}
            <p class="word-popover__note">{reader_word_missing(undefined, locale())}</p>
          {:else}
            <dl class="word-popover__body">
              {@render details?.(word)}
              <dt>{reader_word_transliteration(undefined, locale())}</dt>
              <dd dir="ltr">{entry.transliteration}</dd>
            </dl>
          {/if}
        {/if}
      </PopoverContent>
    </Popover>
{/snippet}

{#each slices as slice, index (index)}
  {#if slice.word === null}{slice.text}{:else if wrap}{const word = $derived(Number(slice.word))}{#snippet plain()}{@render token(word, slice.text)}{/snippet}{@render wrap(plain, word)}{:else}{@render token(slice.word, slice.text)}{/if}
{/each}

<style>
  .word-token {
    background: none;
    border: 0;
    color: inherit;
    cursor: pointer;
    font: inherit;
    padding: 0;
    text-decoration: underline dotted;
    text-decoration-thickness: 1px;
    text-underline-offset: 6px;
    touch-action: manipulation;
  }

  .word-token:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
    border-radius: var(--radius-control-inner);
  }

  :global(.word-popover) {
    font-family: var(--font-sans);
    font-size: var(--text-sm);
    width: min(18rem, calc(100vw - 2rem));
  }

  .word-popover__body {
    display: grid;
    gap: 0.25rem 0.75rem;
    grid-template-columns: max-content 1fr;
    margin: 0;
  }

  .word-popover__body :global(dt) {
    color: var(--muted-foreground);
  }

  .word-popover__body :global(dd) {
    margin: 0;
  }

  .word-popover__note {
    color: var(--muted-foreground);
    margin: 0;
  }
</style>
