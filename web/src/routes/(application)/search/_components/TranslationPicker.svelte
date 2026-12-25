<script lang="ts">
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import type { TranslationCatalogueEntry } from "#lib/data/quran-types.js";
  import type { SearchCopy } from "#lib/i18n/search-copy.js";
  import { hasFootnotes } from "#lib/data/footnotes.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import {
    reader_translations_no_notes,
    reader_translations_with_notes,
  } from "#lib/i18n/m/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { TRANSLATION_CATALOGUE } from "#lib/quran/catalogue.js";
  import { quranWorker } from "#lib/quran/worker-client.js";
  import { searchSelection } from "#lib/stores/search-selection.svelte.js";
  import { storageReport } from "#lib/stores/storage-report.svelte.js";
  import { cn } from "#lib/utils.js";

  import TranslationRow from "./TranslationRow.svelte";

  const SETTINGS_PATH = "/settings";

  let { copy }: { copy: SearchCopy } = $props();

  const msg = { locale: appLocale() };

  let filter = $state("");
  let notesOnly = $state(false);
  let progress = $state<Record<string, { loaded: number; total: number }>>({});

  const filtered = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    const catalogue = notesOnly
      ? TRANSLATION_CATALOGUE.filter((entry) => hasFootnotes(entry.id))
      : TRANSLATION_CATALOGUE;
    if (!q) return catalogue;
    return catalogue.filter(
      (entry) =>
        entry.language.toLowerCase().includes(q) ||
        (entry.translator !== null && entry.translator.toLowerCase().includes(q)) ||
        entry.id.toLowerCase().includes(q) ||
        entry.name.toLowerCase().includes(q),
    );
  });

  const grouped = $derived.by(() => {
    const map = new Map<string, TranslationCatalogueEntry[]>();
    for (const entry of filtered) {
      const arr = map.get(entry.language);
      if (arr) arr.push(entry);
      else map.set(entry.language, [entry]);
    }
    return [...map.entries()].map(([language, entries]) => ({ language, entries }));
  });

  const cachedIds = $derived(new Set(storageReport.artifacts.map((artifact) => artifact.id)));

  $effect(() => {
    const detach = quranWorker.onProgress((p) => {
      progress = { ...progress, [p.script]: { loaded: p.loaded, total: p.total } };
    });
    return detach;
  });
</script>

<OutlineCard aria-label={copy.filterTitle} class="gap-4">
  <h2 class="text-base font-medium text-foreground">{copy.filterTitle}</h2>

  <div class="flex items-center gap-2">
    <label
      class="flex h-11 min-w-0 flex-1 items-center gap-2 rounded-control border border-border bg-background px-3 transition-colors focus-within:border-border-strong focus-within:ring-2 focus-within:ring-focus-ring/40 md:h-9"
    >
      <span class="sr-only">{copy.filterPlaceholder}</span>
      <input
        type="search"
        value={filter}
        oninput={(event) => (filter = event.currentTarget.value)}
        placeholder={copy.filterPlaceholder}
        class="h-auto min-w-0 flex-1 border-0 bg-transparent px-0 py-0 text-base text-foreground outline-none placeholder:text-muted-foreground focus:ring-0 md:text-sm"
      />
    </label>
    <button
      type="button"
      data-notes-filter
      aria-pressed={notesOnly}
      onclick={() => (notesOnly = !notesOnly)}
      class={cn(
        "flex h-11 flex-none cursor-pointer touch-manipulation items-center rounded-control border px-3 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:h-9",
        notesOnly
          ? "border-brand bg-brand/10 text-brand-ink dark:bg-brand/20"
          : "border-border bg-transparent text-foreground-secondary hover:border-border-strong hover:text-foreground",
      )}
    >
      {reader_translations_with_notes(undefined, msg)}
    </button>
  </div>

  {#if grouped.length === 0}
    <p class="px-1 py-2 text-sm text-muted-foreground" role="status">
      {#if notesOnly && filter.trim() === ""}
        {reader_translations_no_notes(undefined, msg)}
      {:else}
        {copy.filterNone}
      {/if}
    </p>
  {/if}

  <div class="flex max-h-96 flex-col gap-4 overflow-y-auto">
    {#each grouped as group (group.language)}
      <section>
        <div class="px-2 py-1 text-xs font-medium text-muted-foreground">
          {group.language}
        </div>
        <ul class="flex flex-col gap-1">
          {#each group.entries as entry (entry.id)}
            <li>
              <TranslationRow
                {entry}
                {copy}
                selected={searchSelection.ids.includes(entry.id)}
                cached={cachedIds.has(entry.id)}
                progress={progress[entry.id] ?? null}
              />
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>

  <a
    href={publicHref(SETTINGS_PATH)}
    class="w-fit text-sm font-medium text-brand-ink underline-offset-4 transition-colors hover:underline"
  >
    {copy.manageStorage}
  </a>
</OutlineCard>
