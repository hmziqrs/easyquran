<script lang="ts">
  import { Icon } from "#lib/components/icon/index.js";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import * as Select from "#lib/components/ui/select/index.js";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import type { BookmarksCopy } from "#lib/i18n/bookmarks-copy.js";
  import type { BookmarkFolder } from "#lib/bookmarks/schema.js";
  import type { EntryLinkAttrs } from "#lib/sessions/entry.js";

  interface RowBookmark {
    readonly id: string;
    readonly folderId: string;
    readonly surah: number;
    readonly ayah: number;
    readonly endSurah?: number | null;
    readonly endAyah?: number | null;
    readonly updatedAt: string;
  }

  let {
    copy,
    bookmark,
    surahName,
    href,
    linkAttrs,
    folder = null,
    folders = [],
    onMove,
    onRemove,
    onSelect,
    selected = false,
    noteIcon = false,
  }: {
    copy: BookmarksCopy;
    bookmark: RowBookmark;
    surahName: string;
    href: string | null;
    linkAttrs?: EntryLinkAttrs;
    folder?: BookmarkFolder | null;
    folders?: readonly BookmarkFolder[];
    onMove?: (bookmarkId: string, folderId: string) => void;
    onRemove: (bookmarkId: string) => void;
    onSelect?: (bookmarkId: string, next: boolean) => void;
    selected?: boolean;
    noteIcon?: boolean;
  } = $props();

  function rangeSuffix(): string {
    const endAyah = bookmark.endAyah;
    if (endAyah === undefined || endAyah === null || endAyah === bookmark.ayah) return "";
    const endSurah = bookmark.endSurah;
    if (endSurah === undefined || endSurah === null || endSurah === bookmark.surah) {
      return `–${endAyah}`;
    }
    return `–${endSurah}:${endAyah}`;
  }

  const reference = $derived(`${surahName} ${bookmark.surah}:${bookmark.ayah}${rangeSuffix()}`);
  const ayahLabel = $derived(`${copy.ayah(bookmark.ayah)}${rangeSuffix()}`);

  const moveItems = $derived(
    folders.map((folderOption) => ({ value: folderOption.id, label: folderOption.name })),
  );

  const savedLabel = $derived.by<string | null>(() => {
    if (bookmark.updatedAt.length === 0) return null;
    const parsed = Date.parse(bookmark.updatedAt);
    if (Number.isNaN(parsed)) return null;
    const days = Math.max(0, Math.floor((Date.now() - parsed) / 86_400_000));
    const when = new Intl.RelativeTimeFormat(copy.locale, { numeric: "auto" }).format(
      -days,
      "day",
    );
    return copy.saved(when);
  });

  const removeButton =
    "inline-flex h-9 items-center gap-1 rounded-control border border-border px-3 text-xs font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
</script>

<li class="flex flex-wrap items-center gap-x-3 gap-y-2 px-4 py-3 transition-colors hover:bg-surface-hover sm:px-6">
  {#if onSelect}
    <Checkbox
      checked={selected}
      onCheckedChange={(checked) => onSelect?.(bookmark.id, checked)}
      aria-label={copy.selectLabel(reference)}
    />
  {/if}
  <Icon name="bookmark" size={15} class="shrink-0 text-primary" />
  <span class="flex min-w-0 flex-1 flex-col gap-1">
    {#if href}
      <a
        {...linkAttrs}
        href={href}
        class="truncate text-sm font-medium text-foreground underline-offset-4 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >{surahName}
        <span class="font-normal text-foreground-secondary">· {ayahLabel}</span></a
      >
    {:else}
      <span class="truncate text-sm font-medium text-foreground"
        >{surahName}
        <span class="font-normal text-foreground-secondary">· {ayahLabel}</span></span
      >
    {/if}
    {#if folder}
      <Tag>{folder.name}</Tag>
    {/if}
    {#if savedLabel !== null || noteIcon}
      <span class="flex items-center gap-2 text-xs text-muted-foreground">
        {#if noteIcon}
          <Icon name="note" size={12} class="shrink-0" />
          <span class="sr-only">{copy.noteLabel}</span>
        {/if}
        {#if savedLabel !== null}{savedLabel}{/if}
      </span>
    {/if}
  </span>

  <span class="flex items-center gap-2">
    {#if onMove}
      <span class="inline-flex items-center gap-1 text-xs text-foreground-secondary">
        <Icon name="rows" size={13} class="text-muted-foreground" />
        {copy.moveTo}
      </span>
      <Select.Root
        type="single"
        value={bookmark.folderId}
        onValueChange={(value) => onMove?.(bookmark.id, value)}
        items={moveItems}
      >
        <Select.Trigger size="sm" aria-label={copy.moveLabel(reference)}>
          <Select.Value />
        </Select.Trigger>
        <Select.Content>
          {#each folders as folderOption (folderOption.id)}
            <Select.Item value={folderOption.id} label={folderOption.name}>
              {folderOption.name}
            </Select.Item>
          {/each}
        </Select.Content>
      </Select.Root>
    {/if}
    <button
      type="button"
      class={removeButton}
      aria-label="{copy.removeLabel}: {reference}"
      onclick={() => onRemove(bookmark.id)}
    >
      <Icon name="x" size={13} />
      {copy.remove}
    </button>
  </span>
</li>
