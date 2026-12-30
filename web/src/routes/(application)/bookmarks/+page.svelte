<script lang="ts">
  import IconTile from "@hmziqrs/brand-svelte/components/icon-tile.svelte";
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import { Container } from "#lib/components/index.js";
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { toast } from "svelte-sonner";
  import { loadQuranData, peekQuranData } from "#lib/data/quran-data-client.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import {
    surahAyahPathFor,
    surahRouteContext,
    type SurahRouteContext,
  } from "#lib/data/quran.js";
  import { peekTranslationName } from "#lib/quran/catalogue.js";
  import { authModal } from "#lib/auth/auth-modal.svelte.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { online } from "#lib/offline/online.svelte.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { bookmarks } from "#lib/bookmarks/store.svelte.js";
  import type { Bookmark } from "#lib/bookmarks/schema.js";
  import { verseKeyOf } from "#lib/bookmarks/schema.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import { getBookmarksCopy } from "#lib/i18n/bookmarks-copy.js";
  import { entryAttrs } from "#lib/sessions/entry.js";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import * as Select from "@hmziqrs/brand-svelte/ui/select";
  import { Icon } from "#lib/components/icon/index.js";
  import { Skeleton } from "@hmziqrs/brand-svelte/ui/skeleton";
  import BookmarkRow from "./_components/BookmarkRow.svelte";
  import FoldersPanel from "./_components/FoldersPanel.svelte";
  import SyncIndicator from "./_components/SyncIndicator.svelte";

  const BOOKMARK_ENTRY = entryAttrs({ origin: "bookmark", exact: true });
  const ARABIC_CTX = surahRouteContext("uthmani");

  function ctxForSavedSource(sourceId: string | null): SurahRouteContext {
    if (sourceId !== null && peekTranslationName(sourceId) !== null) {
      return surahRouteContext(sourceId);
    }
    return ARABIC_CTX;
  }

  const copy = getBookmarksCopy(appLocale());

  let quranData = $state<QuranData | null>(peekQuranData() ?? null);

  const authed = $derived(bookmarks.authed);
  const authUnknown = $derived(authState.unknown);
  const folders = $derived(bookmarks.folders);

  type SortMode = "date" | "folder" | "surah";
  const SORT_MODES: readonly SortMode[] = ["date", "folder", "surah"];
  let sortMode = $state<SortMode>("folder");
  let folderFilter = $state<string>("all");

  const sortItems = [
    { value: "date", label: copy.sortDate },
    { value: "folder", label: copy.sortFolder },
    { value: "surah", label: copy.sortSurah },
  ];
  const folderItems = $derived(folders.map((folder) => ({ value: folder.id, label: folder.name })));
  const filterItems = $derived([{ value: "all", label: copy.filterAll }, ...folderItems]);

  const filteredRows = $derived(
    folderFilter === "all"
      ? bookmarks.bookmarks
      : bookmarks.bookmarks.filter((bookmark) => bookmark.folderId === folderFilter),
  );

  function byNewest(a: Bookmark, b: Bookmark): number {
    return b.updatedAt.localeCompare(a.updatedAt);
  }

  function byVerse(a: Bookmark, b: Bookmark): number {
    return a.surah - b.surah || a.ayah - b.ayah;
  }

  const flatRows = $derived.by<readonly Bookmark[]>(() => {
    if (sortMode === "folder") return [];
    const compare = sortMode === "date" ? byNewest : byVerse;
    return [...filteredRows].sort((a, b) => compare(a, b));
  });

  interface BookmarkGroup {
    readonly id: string;
    readonly label: string;
    readonly rows: readonly Bookmark[];
  }

  const groups = $derived.by<BookmarkGroup[]>(() => {
    const visible = folderFilter === "all" ? folders : folders.filter((f) => f.id === folderFilter);
    return visible.map((folder) => ({
      id: folder.id,
      label: folder.name,
      rows: filteredRows.filter((row) => row.folderId === folder.id).sort((a, b) => byNewest(a, b)),
    }));
  });

  const hasAnyBookmark = $derived(bookmarks.bookmarks.length > 0);

  const FIRST_SYNC_SKELETON_MAX_MS = 10_000;
  let firstSyncWindowElapsed = $state(false);
  const waitingForFirstSync = $derived(
    authed &&
      bookmarks.syncedAt === null &&
      !hasAnyBookmark &&
      online.online &&
      !firstSyncWindowElapsed,
  );
  const loading = $derived(authUnknown || waitingForFirstSync || quranData === null);

  function rowMeta(bookmark: Bookmark): { name: string; href: string } | null {
    const entry = quranData?.surahByNum(bookmark.surah);
    if (entry === undefined) return null;
    return {
      name: entry.name,
      href: surahAyahPathFor(ctxForSavedSource(bookmark.sourceId), entry, bookmark.ayah),
    };
  }

  function hasNote(bookmark: Bookmark): boolean {
    return reader.getNote(verseKeyOf(bookmark.surah, bookmark.ayah)).trim().length > 0;
  }

  let selected = new SvelteSet<string>();

  function toggleSelect(bookmarkId: string, next: boolean): void {
    if (next) selected.add(bookmarkId);
    else selected.delete(bookmarkId);
  }

  function moveSelected(folderId: string): void {
    const folder = bookmarks.folderById(folderId);
    const moved = bookmarks.moveMany([...selected], folderId);
    selected.clear();
    if (moved.length === 0 || folder === undefined) return;
    toast(copy.movedMany(moved.length, folder.name), {
      id: "bookmarks-moved",
      action: { label: copy.undo, onClick: () => bookmarks.restore(moved) },
    });
  }

  function removeRows(ids: readonly string[]): void {
    const removed = bookmarks.removeMany(ids);
    if (removed.length === 0) return;
    toast(removed.length === 1 ? copy.removed : copy.removedMany(removed.length), {
      id: "bookmarks-removed",
      action: { label: copy.undo, onClick: () => bookmarks.restore(removed) },
    });
  }

  function removeSelected(): void {
    const ids = [...selected];
    selected.clear();
    removeRows(ids);
  }

  function deleteFolder(id: string): void {
    const deleted = bookmarks.deleteFolder(id);
    if (deleted === null) return;
    if (folderFilter === id) folderFilter = "all";
    toast(copy.folderDeleted, {
      action: { label: copy.undo, onClick: () => bookmarks.restoreFolder(deleted) },
    });
  }

  function reorderFolder(id: string, direction: -1 | 1): void {
    const movable = folders.filter((folder) => !folder.isDefault);
    const index = movable.findIndex((folder) => folder.id === id);
    const target = index + direction;
    if (index === -1 || target < 0 || target >= movable.length) return;
    const next = [...movable];
    const [moved] = next.splice(index, 1);
    if (moved === undefined) return;
    next.splice(target, 0, moved);
    for (const [slot, folder] of next.entries()) {
      if (folder.position !== slot) bookmarks.setFolderPosition(folder.id, slot);
    }
  }

  onMount(() => {
    bookmarks.hydrate();
    if (peekQuranData() === undefined) {
      void loadQuranData().then(
        (data) => {
          quranData = data;
        },
        () => undefined,
      );
    }
    const skeletonTimer = setTimeout(() => {
      firstSyncWindowElapsed = true;
    }, FIRST_SYNC_SKELETON_MAX_MS);
    return () => clearTimeout(skeletonTimer);
  });
</script>

<svelte:head>
  <title>{copy.title} · EasyQuran</title>
  <meta name="robots" content="noindex, follow" />
</svelte:head>

<div lang={copy.locale} dir={copy.direction}>
  {#snippet rowList(rows: readonly Bookmark[])}
    <ul class="divide-y divide-border">
      {#each rows as bookmark (bookmark.id)}
        {const meta = $derived(rowMeta(bookmark))}
        {#if meta !== null}
          <BookmarkRow
            {copy}
            bookmark={{ ...bookmark, updatedAt: bookmark.createdAt }}
            surahName={meta.name}
            href={meta.href}
            linkAttrs={BOOKMARK_ENTRY}
            folder={folderFilter === "all" && sortMode !== "folder"
              ? (bookmarks.folderById(bookmark.folderId) ?? null)
              : null}
            {folders}
            onMove={(id, folderId) => bookmarks.moveToFolder(id, folderId)}
            onRemove={() => removeRows([bookmark.id])}
            onSelect={toggleSelect}
            selected={selected.has(bookmark.id)}
            noteIcon={hasNote(bookmark)}
          />
        {/if}
      {/each}
    </ul>
  {/snippet}

  <Container class="px-4 py-8 sm:px-6 md:py-12 lg:px-8">
    <div class="flex flex-col gap-8">
      <div class="flex flex-wrap items-center justify-between gap-4">
        <h1 class="text-section font-medium text-foreground">
          {copy.title}
        </h1>
        {#if !authUnknown}
          {#if authed}
            <SyncIndicator
              {copy}
              status={bookmarks.status}
              online={online.online}
              syncedAt={bookmarks.syncedAt}
              storageFailed={bookmarks.storageFailed}
              rejected={bookmarks.rejectedCount}
              capped={bookmarks.cappedCount}
            />
          {:else}
            <span class="text-sm text-muted-foreground">{copy.localOnly}</span>
          {/if}
        {/if}
      </div>

      {#if loading}
        <div class="flex flex-col gap-3" role="status">
          <span class="sr-only">{copy.loading}</span>
          <Skeleton class="h-16 w-full rounded-card" />
          <Skeleton class="h-16 w-full rounded-card" />
          <Skeleton class="h-16 w-full rounded-card" />
        </div>
      {:else}
        {#if authed && !online.online && bookmarks.syncedAt === null}
          <Notice tone="info" title={copy.offline} />
        {/if}
        {#if !hasAnyBookmark}
          <OutlineCard class="flex-row items-center gap-4">
            <IconTile tone="brand">
              <Icon name="bookmark" size={18} />
            </IconTile>
            <p class="max-w-[46rem] text-body text-foreground-secondary">
              {copy.emptyPage}
            </p>
          </OutlineCard>
        {/if}

        <FoldersPanel
          {copy}
          {folders}
          countIn={(id) => bookmarks.countIn(id)}
          onCreate={(name) => bookmarks.createFolder(name)}
          onRename={(id, name) => bookmarks.renameFolder(id, name)}
          onDelete={deleteFolder}
          onReorder={reorderFolder}
        />

        {#if selected.size > 0}
          <div
            class="flex flex-wrap items-center gap-3 rounded-card border border-border px-4 py-3 sm:px-6"
          >
            <span class="text-sm tabular-nums text-foreground-secondary">
              {copy.selected(selected.size)}
            </span>
            <Select.Root
              type="single"
              value={undefined}
              onValueChange={(value) => moveSelected(value)}
              items={folderItems}
            >
              <Select.Trigger size="sm" aria-label={copy.moveSelectedTo}>
                <Select.Value placeholder={copy.moveSelectedTo} />
              </Select.Trigger>
              <Select.Content>
                {#each folders as folder (folder.id)}
                  <Select.Item value={folder.id} label={folder.name}>{folder.name}</Select.Item>
                {/each}
              </Select.Content>
            </Select.Root>
            <Button variant="secondary" size="sm" class="text-danger" onclick={removeSelected}>
              {copy.removeSelected}
            </Button>
            <Button variant="ghost" size="sm" onclick={() => selected.clear()}>
              {copy.clearSelection}
            </Button>
          </div>
        {/if}

        {#if hasAnyBookmark}
          <div class="flex flex-col gap-6">
            <div class="flex flex-wrap items-center gap-x-6 gap-y-2">
              <span class="flex items-center gap-2">
                <span class="text-sm text-muted-foreground">{copy.sortLabel}</span>
                <Select.Root
                  type="single"
                  value={sortMode}
                  onValueChange={(value) => {
                    sortMode = SORT_MODES.find((mode) => mode === value) ?? "folder";
                  }}
                  items={sortItems}
                >
                  <Select.Trigger size="sm" aria-label={copy.sortLabel}>
                    <Select.Value />
                  </Select.Trigger>
                  <Select.Content>
                    {#each sortItems as item (item.value)}
                      <Select.Item value={item.value} label={item.label}>{item.label}</Select.Item>
                    {/each}
                  </Select.Content>
                </Select.Root>
              </span>
              <span class="flex items-center gap-2">
                <span class="text-sm text-muted-foreground">{copy.filterLabel}</span>
                <Select.Root
                  type="single"
                  value={folderFilter}
                  onValueChange={(value) => {
                    folderFilter = value;
                    selected.clear();
                  }}
                  items={filterItems}
                >
                  <Select.Trigger size="sm" aria-label={copy.filterLabel}>
                    <Select.Value />
                  </Select.Trigger>
                  <Select.Content>
                    {#each filterItems as item (item.value)}
                      <Select.Item value={item.value} label={item.label}>{item.label}</Select.Item>
                    {/each}
                  </Select.Content>
                </Select.Root>
              </span>
            </div>

            {#if sortMode === "folder"}
              <div class="flex flex-col gap-6">
                {#each groups as group (group.id)}
                  <section
                    aria-labelledby="bookmarks-group-{group.id}"
                    class="overflow-hidden rounded-card border border-border"
                  >
                    <h2
                      id="bookmarks-group-{group.id}"
                      class="flex items-center justify-between gap-3 border-b border-border px-4 py-3 text-sm font-medium text-muted-foreground sm:px-6"
                    >
                      <span>{group.label}</span>
                      <span class="text-xs tabular-nums">{group.rows.length}</span>
                    </h2>
                    {#if group.rows.length === 0}
                      <p class="px-4 py-4 text-sm text-muted-foreground sm:px-6">{copy.folderEmpty}</p>
                    {:else}
                      {@render rowList(group.rows)}
                    {/if}
                  </section>
                {/each}
              </div>
            {:else if flatRows.length > 0}
              <div class="overflow-hidden rounded-card border border-border">
                {@render rowList(flatRows)}
              </div>
            {/if}
          </div>
        {/if}

        {#if !authed && !authUnknown}
          <OutlineCard class="flex-row flex-wrap items-center justify-between gap-4">
            <p class="max-w-[46rem] text-sm text-foreground-secondary">
              {copy.signInNote}
            </p>
            <Button variant="primary" size="sm" onclick={() => authModal.show("login")}>
              {copy.signIn}
            </Button>
          </OutlineCard>
        {/if}
      {/if}
    </div>
  </Container>
</div>
