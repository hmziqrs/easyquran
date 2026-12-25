<script lang="ts">
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import {
    reader_word_by_word,
    reader_word_by_word_language,
    reader_word_by_word_note,
  } from "#lib/i18n/m/reader.js";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import { WORD_LANGUAGES, wordByWord } from "#lib/stores/word-by-word.svelte.js";
  import { cn } from "#lib/utils.js";
  import SettingSwitch from "./SettingSwitch.svelte";

  const options = $derived({ locale: getLocale() as UiLocale });

  function languageClass(active: boolean): string {
    return cn(
      "h-9 rounded-control border px-3 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
      active
        ? "border-primary bg-primary/10 text-brand-ink dark:bg-primary/20"
        : "border-border bg-transparent text-muted-foreground hover:border-border-strong hover:text-foreground",
    );
  }

  function toggle(): void {
    wordByWord.setOn(!wordByWord.on);
  }
</script>

<SettingRow
  label={reader_word_by_word(undefined, options)}
  description={reader_word_by_word_note(undefined, options)}
  for="reading-word-by-word"
  orientation="horizontal"
>
  <SettingSwitch id="reading-word-by-word" checked={wordByWord.on} onToggle={toggle} />
</SettingRow>

{#if wordByWord.on}
  <SettingRow label={reader_word_by_word_language(undefined, options)} orientation="vertical">
    <div class="flex flex-wrap gap-2 pt-1" role="group" aria-label={reader_word_by_word_language(undefined, options)}>
      {#each WORD_LANGUAGES as source (source.id)}
        <button
          type="button"
          class={languageClass(wordByWord.source?.id === source.id)}
          aria-pressed={wordByWord.source?.id === source.id}
          lang={source.meaningLanguage}
          onclick={() => wordByWord.setSource(source.id)}
        >
          {source.name}
        </button>
      {/each}
    </div>
  </SettingRow>
{/if}
