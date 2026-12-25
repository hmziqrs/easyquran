<script lang="ts">
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { hasFootnotes } from "#lib/data/footnotes.js";
  import type { TranslationCatalogueEntry } from "#lib/data/quran-types.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import { reader_translations_notes } from "#lib/i18n/m/reader.js";
  import type { SearchCopy } from "#lib/i18n/search-copy.js";
  import { translationAuthorKey } from "#lib/quran/translation-groups.js";
  import { quranWorker } from "#lib/quran/worker-client.js";
  import { searchSelection } from "#lib/stores/search-selection.svelte.js";
  import { translationRecents } from "#lib/stores/translation-recents.svelte.js";
  import { formatBytes } from "#lib/utils.js";

  let {
    entry,
    copy,
    selected,
    cached,
    progress,
  }: {
    entry: TranslationCatalogueEntry;
    copy: SearchCopy;
    selected: boolean;
    cached: boolean;
    progress: { loaded: number; total: number } | null;
  } = $props();

  const rtl = $derived(entry.direction === "rtl");
  const pct = $derived(
    progress !== null && progress.total > 0
      ? Math.round((progress.loaded / progress.total) * 100)
      : null,
  );

  function download(): void {
    if (cached || rtl) return;
    void quranWorker.ensureTranslation(entry.id).catch(() => {});
  }

  function toggle(): void {
    searchSelection.toggle(entry.id);
    if (!selected) translationRecents.record(entry.id, Date.now(), translationAuthorKey(entry));
  }
</script>

<div class="flex flex-col gap-2 rounded-control px-3 py-2 text-sm transition-colors hover:bg-surface-hover">
  <div class="flex items-center gap-2">
    <input
      id={`search-t-${entry.id}`}
      type="checkbox"
      checked={selected}
      disabled={rtl}
      onchange={toggle}
      class="size-4 flex-none accent-primary"
    />
    <div class="flex min-w-0 flex-1 flex-col items-start gap-1 py-1 md:flex-row md:items-center md:gap-2 md:py-0">
      <label for={`search-t-${entry.id}`} dir="auto" class="line-clamp-2 min-h-11 w-full min-w-0 text-foreground-secondary rtl:text-right md:line-clamp-1 md:min-h-0 md:w-auto md:flex-1">
        <bdi>{entry.name}</bdi>
        {#if entry.translator !== null}
          <span class="text-muted-foreground"> · <bdi>{entry.translator}</bdi></span>
        {/if}
      </label>
      {#if hasFootnotes(entry.id)}
        <Tag data-row-notes class="flex-none border border-border bg-transparent text-muted-foreground">
          {reader_translations_notes(undefined, { locale: appLocale() })}
        </Tag>
      {/if}
    </div>

    {#if cached}
      <Tag>{copy.cached} · {formatBytes(entry.sizeBytes)}</Tag>
    {:else if rtl}
      <span class="flex-none text-xs text-muted-foreground">{copy.rtlDisabled}</span>
    {:else}
      <button
        type="button"
        onclick={download}
        disabled={pct !== null}
        class="inline-flex h-11 flex-none items-center rounded-control md:h-9 border border-border px-3 text-xs font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground disabled:opacity-50"
      >
        {#if pct !== null}
          {copy.downloading}
        {:else}
          {copy.download}
        {/if}
      </button>
    {/if}
  </div>

  {#if pct !== null && !cached}
    <div class="ms-6 h-1 w-full max-w-64 overflow-hidden rounded-pill bg-foreground/10">
      <div class="h-full rounded-pill bg-primary transition-[width]" style:width={`${pct}%`}></div>
    </div>
  {/if}
</div>
