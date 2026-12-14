<script lang="ts">
  import { onDestroy } from "svelte";
  import { page } from "$app/state";
  import { bookmarks } from "#lib/bookmarks/store.svelte.js";
  import { toggleBookmark } from "#lib/bookmarks/feedback.svelte.js";
  import { parseVerseKey } from "#lib/bookmarks/schema.js";
  import {
    routeContextFromParams,
    translationIdFromSegments,
    type VerseKey,
  } from "#lib/data/quran.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { AUDIO_ENABLED } from "#lib/audio/catalogue.js";
  import { peekQuranData } from "#lib/data/quran-data-client.js";
  import { pins, PINS_MAX, type PinnedLane } from "#lib/stores/pins.svelte.js";
  import type { StackedTranslation } from "#lib/data/quran-types.js";
  import { Icon, type IconName } from "#lib/components/icon/index.js";
  import { Tooltip, TooltipTrigger, TooltipContent } from "#lib/components/ui/tooltip/index.js";
  import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import {
    reader_share_options,
    reader_bookmarks_undo,
    reader_reading_bookmark_here,
    reader_reading_bookmark_saved,
    reader_reading_bookmark_set,
    reader_pin_verse,
    reader_pins_full,
    reader_report_verse,
    reader_unpin_verse,
    reader_verse_more,
    reader_verse_note_close,
    reader_verse_note_open,
  } from "#lib/i18n/m/reader.js";
  import {
    currentReadingBookmark,
    restoreReadingBookmark,
    setReadingBookmark,
  } from "#lib/preferences/reading-bookmark.svelte.js";
  import { toast } from "svelte-sonner";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import { cn } from "#lib/utils.js";
  import ShareDialog from "./ShareDialog.svelte";

  const COPY_FEEDBACK_MS = 1500;
  const NOTE_FEEDBACK_MS = 4000;
  const ACTION_CLASS =
    "verse-action inline-flex size-9 shrink-0 touch-manipulation items-center justify-center rounded-control text-muted-foreground transition-[color,background-color,opacity] duration-150 hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring active:translate-y-px data-[state=open]:bg-brand/10 data-[state=open]:text-brand-ink";
  const ACTIVE_CLASS =
    "bg-brand/10 text-brand-ink hover:bg-brand/10 hover:text-brand-ink dark:bg-brand/20 dark:hover:bg-brand/20";
  const ITEM_ICON_CLASS = "shrink-0 text-muted-foreground";

  let {
    text,
    vKey,
    lanes = [],
  }: {
    text: string;
    vKey: string;
    lanes?: readonly StackedTranslation[];
  } = $props();

  const copy = getReaderUiCopy();
  const noteMsg = { locale: appLocale() };
  const audioActions = AUDIO_ENABLED ? import("#lib/components/audio/AudioVerseActions.svelte") : null;
  // SAFETY: vKey is the `surah:ayah` key of the rendered verse row, built from numeric surah and ayah.
  const verseKeyValue = $derived(vKey as VerseKey);
  const bookmarked = $derived(bookmarks.isMarkedKey(vKey));
  const pinned = $derived(pins.has(vKey));
  const noteOpen = $derived(reader.openNote === verseKeyValue);
  const hasNote = $derived(reader.getNote(verseKeyValue).length > 0);
  const shareTarget = $derived(parseVerseKey(vKey));
  const ayahCount = $derived(
    shareTarget === null ? 0 : (peekQuranData()?.surahByNum(shareTarget.surah)?.ayahCount ?? 0),
  );
  let shareDialogOpen = $state(false);

  function currentSourceId(): string | null {
    const ctx = routeContextFromParams(page.params);
    return ctx.kind === "translation" ? translationIdFromSegments(ctx.lang, ctx.translator) : null;
  }

  const reportSourceId = $derived(currentSourceId());
  let reportOpen = $state(false);

  const savedPlace = $derived(currentReadingBookmark());
  const isReadingBookmark = $derived(
    savedPlace !== null && `${savedPlace.surah}:${savedPlace.ayah}` === verseKeyValue,
  );

  function onSetReadingBookmark(): void {
    const coords = parseVerseKey(vKey);
    if (coords === null) return;
    const previous = setReadingBookmark({ ...coords, sourceId: currentSourceId() });
    toast(reader_reading_bookmark_saved(undefined, noteMsg), {
      id: "reading-bookmark",
      action: {
        label: reader_bookmarks_undo(undefined, noteMsg),
        onClick: () => restoreReadingBookmark(previous),
      },
    });
  }

  function onPin(): void {
    const result = pins.toggle({
      key: vKey,
      sourceId: currentSourceId(),
      text,
      lanes: lanes.map(
        (t): PinnedLane => ({ sourceId: t.sourceId, name: t.name ?? "", text: t.text }),
      ),
    });
    if (result === "full") {
      flashStatus(reader_pins_full({ max: PINS_MAX }, { locale: copy.locale }), NOTE_FEEDBACK_MS);
    }
  }

  function onBookmark(): void {
    const coords = parseVerseKey(vKey);
    if (coords === null) return;
    toggleBookmark({ ...coords, sourceId: currentSourceId() });
  }

  function onNote(event: Event): void {
    // SAFETY: onNote is bound only to the Textarea oninput below; currentTarget is that textarea element.
    const value = (event.currentTarget as HTMLTextAreaElement).value;
    reader.setNote(verseKeyValue, value, currentSourceId());
  }

  let status = $state("");
  let statusTimer: ReturnType<typeof setTimeout> | null = null;
  let mounted = true;

  function flashStatus(message: string, ms: number): void {
    if (!mounted) return;
    status = message;
    if (statusTimer) clearTimeout(statusTimer);
    statusTimer = setTimeout(() => (status = ""), ms);
  }

  async function onCopy(): Promise<void> {
    const ok = await reader.copyVerse(vKey, text);
    if (ok) flashStatus(copy.verse.copied, COPY_FEEDBACK_MS);
  }

  async function onShare(): Promise<void> {
    const result = await reader.shareVerse(vKey, text);
    if (result === "copied") flashStatus(copy.verse.copied, COPY_FEEDBACK_MS);
    else if (result === "link-copied") flashStatus(copy.verse.shareFailed, NOTE_FEEDBACK_MS);
    else if (result === "failed") flashStatus(copy.verse.shareUnavailable, NOTE_FEEDBACK_MS);
  }

  function readingPlaceLabel(): string {
    if (isReadingBookmark) return reader_reading_bookmark_here(undefined, noteMsg);
    return reader_reading_bookmark_set(undefined, noteMsg);
  }

  function noteLabel(): string {
    if (noteOpen) return reader_verse_note_close(undefined, noteMsg);
    return reader_verse_note_open(undefined, noteMsg);
  }

  onDestroy(() => {
    mounted = false;
    if (statusTimer) clearTimeout(statusTimer);
  });
</script>

{#snippet verseAction({
  onclick,
  label,
  icon,
  active,
  pressed,
}: {
  onclick: () => void;
  label: string;
  icon: IconName;
  active: boolean;
  pressed?: boolean;
})}
  <Tooltip>
    <TooltipTrigger>
      {#snippet child({ props })}
        <button
          {...props}
          type="button"
          {onclick}
          aria-label={label}
          aria-pressed={pressed}
          data-active={active || undefined}
          class={cn(ACTION_CLASS, active && ACTIVE_CLASS)}
        >
          <Icon name={icon} size={16} />
        </button>
      {/snippet}
    </TooltipTrigger>
    <TooltipContent>{label}</TooltipContent>
  </Tooltip>
{/snippet}

<div class="verse-toolbar absolute inset-x-0 top-4 flex items-center justify-between gap-2">
  <span
    class="inline-flex h-6 items-center rounded-control border border-border px-2 text-xs font-medium tabular-nums text-muted-foreground"
    >{vKey}</span
  >
  <div class="flex min-w-0 items-center gap-1">
    {#if status}
      <span role="status" class="truncate pe-2 text-xs text-muted-foreground">{status}</span>
    {/if}
    {#if audioActions !== null && shareTarget !== null}
      {#await audioActions then module}
        <module.default
          variant="button"
          surah={shareTarget.surah}
          ayah={shareTarget.ayah}
          {ayahCount}
          class={ACTION_CLASS}
        />
      {/await}
    {/if}
    {@render verseAction({
      onclick: onBookmark,
      label: bookmarked ? copy.verse.removeBookmark : copy.verse.bookmarkVerse,
      icon: bookmarked ? "bookmark-fill" : "bookmark",
      active: bookmarked,
      pressed: bookmarked,
    })}
    {@render verseAction({
      onclick: onPin,
      label: pinned ? reader_unpin_verse(undefined, noteMsg) : reader_pin_verse(undefined, noteMsg),
      icon: "pin",
      active: pinned,
      pressed: pinned,
    })}
    {#if hasNote || noteOpen}
      {@render verseAction({
        onclick: () => reader.toggleNote(verseKeyValue),
        label: noteLabel(),
        icon: "note",
        active: true,
        pressed: noteOpen,
      })}
    {/if}
    <DropdownMenu.Root>
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <DropdownMenu.Trigger
              {...props}
              aria-label={reader_verse_more(undefined, noteMsg)}
              class={ACTION_CLASS}
            >
              <Icon name="dots" size={16} />
            </DropdownMenu.Trigger>
          {/snippet}
        </TooltipTrigger>
        <TooltipContent>{reader_verse_more(undefined, noteMsg)}</TooltipContent>
      </Tooltip>
      <DropdownMenu.Content align="end" class="min-w-56">
        <DropdownMenu.Group>
          <DropdownMenu.Item onSelect={onCopy}>
            <Icon name="copy" size={16} class={ITEM_ICON_CLASS} />
            {copy.verse.copyAyah}
          </DropdownMenu.Item>
          <DropdownMenu.Item onSelect={onShare}>
            <Icon name="share" size={16} class={ITEM_ICON_CLASS} />
            {copy.verse.shareVerse}
          </DropdownMenu.Item>
          <DropdownMenu.Item onSelect={() => (shareDialogOpen = true)}>
            <Icon name="image" size={16} class={ITEM_ICON_CLASS} />
            {reader_share_options(undefined, noteMsg)}
          </DropdownMenu.Item>
        </DropdownMenu.Group>
        <DropdownMenu.Separator />
        <DropdownMenu.Group>
          <DropdownMenu.Item onSelect={() => reader.toggleNote(verseKeyValue)}>
            <Icon name="note" size={16} class={ITEM_ICON_CLASS} />
            {noteLabel()}
          </DropdownMenu.Item>
          <DropdownMenu.Item onSelect={onSetReadingBookmark}>
            <Icon name="book" size={16} class={ITEM_ICON_CLASS} />
            <span class="flex-1">{readingPlaceLabel()}</span>
            {#if isReadingBookmark}
              <Icon name="check" size={16} class="shrink-0 text-brand-ink" />
            {/if}
          </DropdownMenu.Item>
          {#if audioActions !== null && shareTarget !== null}
            {#await audioActions then module}
              <module.default
                variant="menu"
                surah={shareTarget.surah}
                ayah={shareTarget.ayah}
                {ayahCount}
              />
            {/await}
          {/if}
        </DropdownMenu.Group>
        {#if reportSourceId !== null}
          <DropdownMenu.Separator />
          <DropdownMenu.Item onSelect={() => (reportOpen = true)}>
            <Icon name="flag" size={16} class={ITEM_ICON_CLASS} />
            {reader_report_verse(undefined, noteMsg)}
          </DropdownMenu.Item>
        {/if}
      </DropdownMenu.Content>
    </DropdownMenu.Root>
  </div>
</div>

{#if reportOpen && reportSourceId !== null}
  {#await import("./ReportVerseDialog.svelte") then dialog}
    <dialog.default bind:open={reportOpen} sourceId={reportSourceId} verseKey={vKey} />
  {/await}
{/if}

{#if shareDialogOpen && shareTarget !== null}
  <ShareDialog
    bind:open={shareDialogOpen}
    surah={shareTarget.surah}
    ayah={shareTarget.ayah}
    currentText={text}
  />
{/if}

{#if noteOpen}
  <div class="verse-note mt-4 flex flex-col gap-2 rounded-card border border-border p-4 animate-fade-up">
    <span class="text-xs font-medium text-muted-foreground">
      {copy.verse.yourNote}
    </span>
    <Textarea
      value={reader.getNote(verseKeyValue)}
      oninput={onNote}
      rows={3}
      aria-label={copy.verse.yourNote}
      placeholder={copy.verse.notePlaceholder}
      class="resize-y rounded-control border-border bg-transparent px-3 py-2 text-sm text-foreground"
    />
    <span class="text-xs text-muted-foreground">{copy.verse.noteSaved}</span>
  </div>
{/if}

<style>
  :global([data-reader-mode="reading"]) .verse-toolbar,
  :global([data-reader-mode="reading"]) .verse-note {
    display: none;
  }

  @media (hover: hover) and (pointer: fine) {
    .verse-toolbar :global(.verse-action:not([data-active])) {
      opacity: 0.5;
    }

    :global(.verse-row:hover) .verse-toolbar :global(.verse-action),
    :global(.verse-row:focus-within) .verse-toolbar :global(.verse-action),
    .verse-toolbar :global(.verse-action[data-state="open"]) {
      opacity: 1;
    }
  }
</style>
