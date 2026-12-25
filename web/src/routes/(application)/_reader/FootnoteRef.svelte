<script lang="ts">
  import { Popover, PopoverContent, PopoverTrigger } from "@hmziqrs/brand-svelte/ui/popover";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import { TRANSLATION_BY_ID } from "#lib/data/translations.js";
  import {
    reader_footnote_failed,
    reader_footnote_loading,
    reader_footnote_offline,
    reader_footnote_retry,
  } from "#lib/i18n/m/reader.js";
  import { loadSurahNotes, surahNotes } from "./footnote-notes.svelte.js";

  let {
    label,
    title,
    markers,
    sourceId,
    surah,
    ayah,
  }: {
    label: string;
    title: string;
    markers: readonly string[];
    sourceId: string;
    surah: number;
    ayah: number;
  } = $props();

  let open = $state(false);
  let failure = $state<"failed" | "offline" | null>(null);

  const entry = $derived(TRANSLATION_BY_ID.get(sourceId));
  const msg = $derived({ locale: getLocale() as UiLocale });
  const texts = $derived.by(() => {
    const verse = surahNotes(sourceId, surah)?.get(ayah);
    return markers.flatMap((marker) => verse?.get(marker) ?? []);
  });

  async function load(): Promise<void> {
    failure = null;
    try {
      await loadSurahNotes(sourceId, surah);
    } catch {
      failure = navigator.onLine ? "failed" : "offline";
    }
  }

  function onOpenChange(next: boolean): void {
    if (next && texts.length === 0) void load();
  }
</script>

<Popover bind:open {onOpenChange}>
  <PopoverTrigger>
    {#snippet child({ props })}
      <button
        {...props}
        type="button"
        class="footnote-ref rounded-control-inner text-brand-ink transition-colors hover:bg-brand/10 focus-visible:outline-2 focus-visible:outline-focus-ring data-[state=open]:bg-brand/10"
        aria-label={title}
        data-footnote={markers.join(" ")}>{label}</button
      >
    {/snippet}
  </PopoverTrigger><PopoverContent
    class="max-h-(--bits-popover-content-available-height) w-[min(22rem,calc(100vw-2rem))] overflow-y-auto"
    collisionPadding={16}
    aria-label={title}
  >
    <p class="text-xs font-medium text-muted-foreground">{title}</p>
    <div aria-live="polite">
      {#if texts.length > 0}
        {#each texts as text, index (index)}
          <p
            class="footnote-text text-sm text-foreground"
            dir={entry?.direction ?? "auto"}
            lang={entry?.languageCode}
          >
            {text}
          </p>
        {/each}
      {:else if failure === null}
        <p class="text-sm text-muted-foreground">{reader_footnote_loading(undefined, msg)}</p>
      {:else}
        <p class="text-sm text-muted-foreground">
          {failure === "offline"
            ? reader_footnote_offline(undefined, msg)
            : reader_footnote_failed(undefined, msg)}
        </p>
        <button
          type="button"
          class="mt-2 inline-flex h-9 items-center rounded-control border border-border px-3 text-xs font-medium text-foreground transition-colors hover:border-border-strong hover:bg-brand/5 focus-visible:outline-2 focus-visible:outline-focus-ring"
          onclick={() => void load()}
        >
          {reader_footnote_retry(undefined, msg)}
        </button>
      {/if}
    </div>
  </PopoverContent>
</Popover>

<style>
  .footnote-ref {
    cursor: pointer;
    display: inline-block;
    font-family: var(--font-sans);
    font-size: max(0.7em, 0.75rem);
    font-variant-numeric: tabular-nums;
    font-weight: var(--font-weight-semibold);
    line-height: 1.4;
    margin-inline: 1px;
    padding: 0;
    position: relative;
    text-align: center;
    user-select: none;
    vertical-align: super;
  }

  .footnote-ref::after {
    content: "";
    inset: -10px -6px;
    position: absolute;
  }

  .footnote-text {
    line-height: 1.7;
    margin-top: 4px;
    text-align: start;
    white-space: pre-line;
  }

  .footnote-text:dir(rtl) {
    font-family: "Noto Naskh Arabic", var(--font-arabic-ui);
    font-size: var(--text-lg);
    line-height: 2;
  }
</style>
