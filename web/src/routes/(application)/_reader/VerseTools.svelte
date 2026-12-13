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
    reader_verse_note,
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
  // SAFETY: vKey is the `surah:ayah` key of the rendered verse row, built from numeric surah and ayah.
  const verseKeyValue = $derived(vKey as VerseKey);
  const bookmarked = $derived(bookmarks.isMarkedKey(vKey));
  const pinned = $derived(pins.has(vKey));
  const noteOpen = $derived(reader.openNote === verseKeyValue);
  const hasNote = $derived(reader.getNote(verseKeyValue).length > 0);
  const shareTarget = $derived(parseVerseKey(vKey));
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
      flashShareNote(reader_pins_full({ max: PINS_MAX }, { locale: copy.locale }));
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

  let copied = $state(false);
  let sharedCopied = $state(false);
  let shareNote = $state("");
  let copyTimer: ReturnType<typeof setTimeout> | null = null;
  let shareTimer: ReturnType<typeof setTimeout> | null = null;
  let mounted = true;

  async function onCopy() {
    const ok = await reader.copyVerse(vKey, text);
    if (!ok || !mounted) return;
    copied = true;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => (copied = false), COPY_FEEDBACK_MS);
  }

  function flashShareNote(message: string) {
    if (!mounted) return;
    shareNote = message;
    if (shareTimer) clearTimeout(shareTimer);
    shareTimer = setTimeout(() => (shareNote = ""), 4000);
  }

  function flashSharedCopied() {
    if (!mounted) return;
    shareNote = "";
    sharedCopied = true;
    if (shareTimer) clearTimeout(shareTimer);
    shareTimer = setTimeout(() => (sharedCopied = false), COPY_FEEDBACK_MS);
  }

  async function onShare() {
    const result = await reader.shareVerse(vKey, text);
    if (result === "copied") {
      flashSharedCopied();
      return;
    }
    if (result === "link-copied") flashShareNote(copy.verse.shareFailed);
    else if (result === "failed") flashShareNote(copy.verse.shareUnavailable);
  }

  onDestroy(() => {
    mounted = false;
    if (copyTimer) clearTimeout(copyTimer);
    if (shareTimer) clearTimeout(shareTimer);
  });
</script>

<div
  class="verse-toolbar absolute inset-x-0 top-4 flex items-center justify-between gap-2 [@media(pointer:coarse)]:top-3"
>
  <span class="inline-flex items-center rounded-control border border-border bg-surface px-2 py-1 text-xs font-medium tabular-nums text-foreground-secondary">{vKey}</span>
  <div class="flex items-center gap-1">
    {#snippet verseAction({ onclick, label, ariaLabel, icon, activeClass, pressed }: { onclick: (e: MouseEvent) => void; label: string; ariaLabel: string; icon: IconName; activeClass?: string; pressed?: boolean })}
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <button
              {...props}
              type="button"
              onclick={onclick}
              aria-label={ariaLabel}
              aria-pressed={pressed}
              class={cn(
                "flex size-8 touch-manipulation items-center justify-center rounded-button transition-colors hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring active:translate-y-px [@media(pointer:coarse)]:size-10",
                activeClass ?? "text-foreground-secondary hover:text-foreground",
              )}
            >
              <Icon name={icon} size={15} />
            </button>
          {/snippet}
        </TooltipTrigger>
        <TooltipContent>{label}</TooltipContent>
      </Tooltip>
    {/snippet}

    {#if shareNote}
      <span role="status" class="share-note text-xs text-muted-foreground">{shareNote}</span>
    {/if}
    {@render verseAction({
      onclick: onPin,
      label: pinned ? reader_unpin_verse(undefined, noteMsg) : reader_pin_verse(undefined, noteMsg),
      ariaLabel: pinned ? reader_unpin_verse(undefined, noteMsg) : reader_pin_verse(undefined, noteMsg),
      icon: "pin",
      activeClass: pinned ? "bg-brand/10 text-primary dark:bg-brand/20" : undefined,
      pressed: pinned,
    })}
    {@render verseAction({
      onclick: onBookmark,
      label: bookmarked ? copy.verse.removeBookmark : copy.verse.bookmark,
      ariaLabel: bookmarked ? copy.verse.removeBookmark : copy.verse.bookmarkVerse,
      icon: bookmarked ? "bookmark-fill" : "bookmark",
      activeClass: bookmarked ? "bg-brand/10 text-primary dark:bg-brand/20" : undefined,
      pressed: bookmarked,
    })}
    {@render verseAction({
      onclick: onSetReadingBookmark,
      label: reader_reading_bookmark_set(undefined, noteMsg),
      ariaLabel: isReadingBookmark
        ? reader_reading_bookmark_here(undefined, noteMsg)
        : reader_reading_bookmark_set(undefined, noteMsg),
      icon: "book",
      activeClass: isReadingBookmark ? "bg-brand/10 text-primary dark:bg-brand/20" : undefined,
      pressed: isReadingBookmark,
    })}
    {@render verseAction({
      onclick: onCopy,
      label: copied ? copy.verse.copied : copy.verse.copy,
      ariaLabel: copy.verse.copyAyah,
      icon: copied ? "check" : "copy",
      activeClass: copied ? "bg-brand/10 text-primary dark:bg-brand/20" : undefined,
    })}
    {@render verseAction({
      onclick: onShare,
      label: sharedCopied ? copy.verse.copied : copy.verse.share,
      ariaLabel: copy.verse.shareVerse,
      icon: sharedCopied ? "check" : "share",
      activeClass: sharedCopied ? "bg-brand/10 text-primary dark:bg-brand/20" : undefined,
    })}
    {@render verseAction({
      onclick: () => (shareDialogOpen = true),
      label: reader_share_options(undefined, noteMsg),
      ariaLabel: reader_share_options(undefined, noteMsg),
      icon: "image",
    })}
    {#if reportSourceId !== null}
      {@render verseAction({
        onclick: () => (reportOpen = true),
        label: reader_report_verse(undefined, noteMsg),
        ariaLabel: reader_report_verse(undefined, noteMsg),
        icon: "flag",
      })}
    {/if}
    {#if AUDIO_ENABLED && shareTarget !== null}
      {#await import("#lib/components/audio/AudioVerseActions.svelte") then audioActions}
        <audioActions.default
          surah={shareTarget.surah}
          ayah={shareTarget.ayah}
          ayahCount={peekQuranData()?.surahByNum(shareTarget.surah)?.ayahCount ?? 0}
        />
      {/await}
    {/if}
    {@render verseAction({
      onclick: () => reader.toggleNote(verseKeyValue),
      label: reader_verse_note(undefined, noteMsg),
      ariaLabel: noteOpen
        ? reader_verse_note_close(undefined, noteMsg)
        : reader_verse_note_open(undefined, noteMsg),
      icon: "note",
      activeClass: noteOpen || hasNote ? "bg-brand/10 text-primary dark:bg-brand/20" : undefined,
      pressed: noteOpen,
    })}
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
  <div class="verse-note mt-4 flex flex-col gap-2 rounded-card border border-border bg-surface p-4 animate-fade-up">
    <span class="text-xs font-medium text-muted-foreground">
      {copy.verse.yourNote}
    </span>
    <Textarea
      value={reader.getNote(verseKeyValue)}
      oninput={onNote}
      rows={3}
      aria-label={copy.verse.yourNote}
      placeholder={copy.verse.notePlaceholder}
      class="resize-y rounded-control border-border bg-background px-3 py-2 text-sm text-foreground"
    />
    <span class="text-xs text-muted-foreground">{copy.verse.noteSaved}</span>
  </div>
{/if}

<style>
  :global([data-reader-mode="reading"]) .verse-toolbar,
  :global([data-reader-mode="reading"]) .verse-note {
    display: none;
  }

  .share-note {
    bottom: calc(100% + 2px);
    inset-inline-end: 0;
    position: absolute;
    white-space: nowrap;
  }
</style>
