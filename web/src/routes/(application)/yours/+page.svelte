<script lang="ts">
  import IconTile from "@hmziqrs/brand-svelte/components/icon-tile.svelte";
  import TabStrip from "@hmziqrs/brand-svelte/components/tab-strip.svelte";
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import { onMount } from "svelte";
  import { loadQuranData, peekQuranData } from "#lib/data/quran-data-client.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import {
    surahAyahPathFor,
    surahRouteContext,
    type SurahRouteContext,
  } from "#lib/data/quran.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { getBookmarksCopy } from "#lib/i18n/bookmarks-copy.js";
  import { bookmarksPageHref, readerHrefFor, yoursPageHref } from "#lib/i18n/reader.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { Seo, Icon } from "#lib/components/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import { Skeleton } from "@hmziqrs/brand-svelte/ui/skeleton";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { bookmarks } from "#lib/bookmarks/store.svelte.js";
  import { verseKeyOf, type Bookmark } from "#lib/bookmarks/schema.js";
  import BookmarkRow from "#src/routes/(application)/bookmarks/_components/BookmarkRow.svelte";
  import { openVerseAt } from "#lib/reader/resume.js";
  import { homeLayout, type HomeWidgetId } from "#lib/home/layout.svelte.js";
  import { entryAttrs } from "#lib/sessions/entry.js";
  import ReaderShell from "#src/routes/(application)/_reader/ReaderShell.svelte";
  import IndexTabs from "#src/routes/(application)/_reader/IndexTabs.svelte";
  import ContinueThreads from "./_components/ContinueThreads.svelte";
  import ReadingBookmarkCard from "./_components/ReadingBookmarkCard.svelte";
  import ThreadHistory from "./_components/ThreadHistory.svelte";
  import ReadingInsights from "./_components/ReadingInsights.svelte";
  import ReadingGoals from "./_components/ReadingGoals.svelte";
  import NotesLibrary from "./_components/NotesLibrary.svelte";
  import { homeCards, type HomeCard } from "#lib/home/cards.svelte.js";
  import CardTile from "#lib/home/CardTile.svelte";
  import CardForm from "#lib/home/CardForm.svelte";
  import { cardUndoState, undoCardRemoval } from "#lib/home/card-undo.svelte.js";
  import { fetchDailyAyah, type DailyAyah } from "#lib/home/daily-ayah.js";
  import {
    languageLabelFor,
    readingChoice,
    suggestedChoice,
    translationForLanguage,
    type ReadingChoice,
  } from "#lib/home/reading-choice.svelte.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { peekTranslationName } from "#lib/quran/catalogue.js";
  import {
    reader_bookmarks_ayah,
    reader_bookmarks_empty_page,
    reader_home_done,
    reader_home_edit,
    reader_home_hide,
    reader_home_hidden,
    reader_home_move_down,
    reader_home_move_up,
    reader_home_read_in,
    reader_home_read_in_arabic,
    reader_home_read_in_with,
    reader_widget_daily_ayah_open,
    reader_widget_daily_ayah_title,
    reader_widget_daily_ayah_unavailable,
    reader_widget_most_read_title,
    reader_widget_notes_empty,
    reader_widget_notes_title,
    reader_cards_title,
    reader_threads_history,
    reader_cards_empty,
    reader_cards_add,
    reader_cards_full,
    reader_cards_removed,
    reader_bookmarks_undo,
    reader_notes_view_all,
    reader_yours_tab_notes,
    reader_yours_tab_overview,
  } from "#lib/i18n/m/reader.js";

  const ARABIC_CTX: SurahRouteContext = surahRouteContext("uthmani");

  function ctxForSavedSource(sourceId: string | null | undefined): SurahRouteContext {
    if (sourceId !== null && sourceId !== undefined && peekTranslationName(sourceId) !== null) {
      return surahRouteContext(sourceId);
    }
    return ARABIC_CTX;
  }

  const locale = appLocale();
  const copy = getReaderUiCopy(locale);
  const msgOptions = { locale };
  const rowCopy = getBookmarksCopy(locale);

  const h = {
    edit: reader_home_edit(undefined, msgOptions),
    done: reader_home_done(undefined, msgOptions),
    hide: reader_home_hide(undefined, msgOptions),
    moveUp: reader_home_move_up(undefined, msgOptions),
    moveDown: reader_home_move_down(undefined, msgOptions),
    hidden: reader_home_hidden(undefined, msgOptions),
    bookmarksEmpty: reader_bookmarks_empty_page(undefined, msgOptions),
    notesTitle: reader_widget_notes_title(undefined, msgOptions),
    notesEmpty: reader_widget_notes_empty(undefined, msgOptions),
    mostReadTitle: reader_widget_most_read_title(undefined, msgOptions),
    dailyAyahTitle: reader_widget_daily_ayah_title(undefined, msgOptions),
    dailyAyahUnavailable: reader_widget_daily_ayah_unavailable(undefined, msgOptions),
    dailyAyahOpen: reader_widget_daily_ayah_open(undefined, msgOptions),
    readIn: reader_home_read_in(undefined, msgOptions),
    readInArabic: reader_home_read_in_arabic(undefined, msgOptions),
    readInWith: (language: string): string =>
      reader_home_read_in_with({ language }, msgOptions),
    historyTitle: reader_threads_history(undefined, msgOptions),
    cards: {
      title: reader_cards_title(undefined, msgOptions),
      empty: reader_cards_empty(undefined, msgOptions),
      add: reader_cards_add(undefined, msgOptions),
      full: reader_cards_full(undefined, msgOptions),
    },
  };

  let mounted = $state(false);
  let editing = $state(false);

  const widgets = $derived(homeLayout.entries);

  function widgetTitle(id: HomeWidgetId): string {
    if (id === "continue-reading") return copy.index.yoursContinue;
    if (id === "recents") return h.historyTitle;
    if (id === "notes") return h.notesTitle;
    if (id === "most-read") return h.mostReadTitle;
    if (id === "daily-ayah") return h.dailyAyahTitle;
    if (id === "cards") return h.cards.title;
    return copy.nav.bookmarks;
  }

  let formCard = $state<"new" | HomeCard | null>(null);
  let addCardButton = $state<HTMLElement | null>(null);
  let undoButton = $state<HTMLButtonElement | null>(null);

  const undo = $derived(cardUndoState());

  $effect(() => {
    if (undo !== null) undoButton?.focus();
  });

  function openAddForm(): void {
    formCard = "new";
  }

  function openEditForm(card: HomeCard): void {
    formCard = card;
  }

  function closeCardForm(): void {
    formCard = null;
    addCardButton?.focus();
  }

  function undoRemove(): void {
    undoCardRemoval();
  }

  $effect(() => {
    void authState.status;
    void authState.user;
    reader.syncNotes();
  });
  const notesRows = $derived(reader.noteEntries.slice(0, 5));

  let view = $state<"overview" | "notes">("overview");
  const viewItems = [
    { value: "overview", label: reader_yours_tab_overview(undefined, msgOptions) },
    { value: "notes", label: reader_yours_tab_notes(undefined, msgOptions) },
  ];

  let dailyAyah = $state<DailyAyah | null>(null);
  let dailyAyahLoaded = $state(false);

  interface ChoiceOption {
    readonly choice: ReadingChoice;
    readonly label: string;
  }
  let choiceOptions = $state.raw<readonly ChoiceOption[]>([]);

  function buildChoiceOptions(): void {
    const options: ChoiceOption[] = [{ choice: { mode: "arabic" }, label: h.readInArabic }];
    const suggested = suggestedChoice();
    const push = (choice: ReadingChoice): void => {
      if (choice.mode !== "translation") return;
      if (options.some((option) => option.choice.mode === "translation" && option.choice.sourceId === choice.sourceId)) {
        return;
      }
      const language = languageLabelFor(choice.sourceId) ?? "";
      options.push({ choice, label: h.readInWith(language) });
    };
    if (suggested.mode === "translation") push(suggested);
    const english = translationForLanguage("en");
    if (english !== null) push({ mode: "translation", sourceId: english });
    choiceOptions = options;
  }

  const continueCtx = $derived.by<SurahRouteContext>(() => {
    const chosen = readingChoice.chosen;
    if (chosen !== null && chosen.mode === "translation") {
      return surahRouteContext(chosen.sourceId);
    }
    return ARABIC_CTX;
  });

  function widgetIndex(id: HomeWidgetId): number {
    return widgets.findIndex((widget) => widget.id === id);
  }

  const recentsLimit = $derived(homeLayout.entries[widgetIndex("recents")]?.settings.count ?? 5);

  let quranData = $state<QuranData | undefined>(peekQuranData());

  interface BookmarkPreviewRow {
    readonly bookmark: Bookmark;
    readonly name: string;
    readonly href: string;
    readonly hasNote: boolean;
  }

  const BOOKMARK_ENTRY = entryAttrs({ origin: "bookmark", exact: true });

  const bookmarkCount = $derived(bookmarks.bookmarks.length);

  const bookmarkRows = $derived.by<BookmarkPreviewRow[]>(() => {
    const data = quranData;
    if (!data) return [];
    return bookmarks.bookmarks.slice(0, 5).flatMap((bookmark) => {
      const surah = data.surahByNum(bookmark.surah);
      if (!surah) return [];
      return [
        {
          bookmark,
          name: surah.name,
          href: surahAyahPathFor(ctxForSavedSource(bookmark.sourceId), surah, bookmark.ayah),
          hasNote: reader.getNote(verseKeyOf(bookmark.surah, bookmark.ayah)).trim().length > 0,
        },
      ];
    });
  });

  function openNote(note: { surah: number; ayah: number }): void {
    void openVerseAt(note.surah, note.ayah, undefined, ARABIC_CTX);
  }

  function firstNoteLine(text: string): string {
    return text.split("\n")[0] ?? text;
  }

  onMount(() => {
    mounted = true;
    homeLayout.hydrate();
    homeCards.hydrate();
    readingChoice.hydrate();
    if (readingChoice.chosen === null) buildChoiceOptions();
    reader.hydrate();
    void fetchDailyAyah().then((ayah) => {
      dailyAyah = ayah;
      dailyAyahLoaded = true;
    });
    if (peekQuranData() === undefined) {
      void loadQuranData().then(
        (data) => {
          quranData = data;
        },
        () => undefined,
      );
    }
  });

  const actionPill =
    "inline-flex h-9 items-center gap-2 rounded-control border border-border px-3 text-xs font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
  const reorderBtn =
    "inline-flex size-9 items-center justify-center rounded-control border border-border text-xs text-foreground-secondary transition-colors hover:border-border-strong hover:bg-brand/5 hover:text-foreground disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
</script>

<svelte:head>
  <title>{copy.index.yoursTitle} · EasyQuran</title>
</svelte:head>

<Seo path={yoursPageHref()} title={copy.seo.yoursTitle} description={copy.seo.yoursDescription} />

{#snippet editControls(id: HomeWidgetId)}
  {#if editing}
    <span class="flex flex-none items-center gap-1">
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <button
              {...props}
              type="button"
              class={reorderBtn}
              aria-label="{h.moveUp}: {widgetTitle(id)}"
              disabled={widgetIndex(id) === 0}
              onclick={() => homeLayout.move(id, -1)}>↑</button
            >
          {/snippet}
        </TooltipTrigger>
        <TooltipContent>{h.moveUp}</TooltipContent>
      </Tooltip>
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <button
              {...props}
              type="button"
              class={reorderBtn}
              aria-label="{h.moveDown}: {widgetTitle(id)}"
              disabled={widgetIndex(id) === widgets.length - 1}
              onclick={() => homeLayout.move(id, 1)}>↓</button
            >
          {/snippet}
        </TooltipTrigger>
        <TooltipContent>{h.moveDown}</TooltipContent>
      </Tooltip>
      <button
        type="button"
        class={actionPill}
        onclick={() => homeLayout.toggle(id)}>{h.hide}</button
      >
    </span>
  {/if}
{/snippet}

<ReaderShell textTools={false}>
  {#snippet header()}
    <h1 class="sr-only">{copy.index.yoursTitle}</h1>
    <IndexTabs active="yours" />
  {/snippet}

  <TooltipProvider delayDuration={300}>
  <div class="flex flex-col gap-8 pb-8">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <TabStrip
        variant="segmented"
        driver="pressed"
        label={copy.index.yoursTitle}
        items={viewItems}
        value={view}
        onvaluechange={(value) => {
          view = value === "notes" ? "notes" : "overview";
        }}
      />
      {#if view === "overview"}
        <button
          type="button"
          class={[
            "inline-flex h-9 items-center gap-2 rounded-control border px-3 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
            editing
              ? "border-transparent bg-brand/10 text-brand-ink dark:bg-brand/20"
              : "border-border text-foreground-secondary hover:border-border-strong hover:bg-brand/5 hover:text-foreground",
          ]}
          aria-pressed={editing}
          onclick={() => (editing = !editing)}
        >
          {editing ? h.done : h.edit}
        </button>
      {/if}
    </div>

    {#if mounted && readingChoice.chosen === null && choiceOptions.length > 1}
      <div class="flex flex-wrap items-center gap-2">
        <span class="text-sm font-medium text-muted-foreground">{h.readIn}</span>
        {#each choiceOptions as option (option.label)}
          <button
            type="button"
            class={actionPill}
            onclick={() => readingChoice.choose(option.choice)}
          >
            {option.label}
          </button>
        {/each}
      </div>
    {/if}

    {#if editing}
      <div class="flex flex-col gap-2">
        <p class="text-sm font-medium text-muted-foreground">{h.hidden}</p>
        <div class="flex flex-wrap items-center gap-2">
          {#each widgets as widget (widget.id)}
            {#if !widget.visible}
              <button
                type="button"
                class="inline-flex h-9 items-center gap-1 rounded-control border border-dashed border-border-strong px-3 text-xs font-medium text-foreground-secondary transition-colors hover:border-border hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                onclick={() => homeLayout.toggle(widget.id)}
                >{widgetTitle(widget.id)}
                <span aria-hidden="true">+</span></button
              >
            {/if}
          {/each}
        </div>
      </div>
    {/if}

    {#if view === "notes"}
      <NotesLibrary {quranData} />
    {:else if mounted}
      <ReadingBookmarkCard {quranData} />

      <div class={editing ? "flex flex-col gap-8" : "grid grid-cols-1 items-start gap-8 lg:grid-cols-2"}>
      {#each widgets as widget (widget.id)}
        {#if widget.visible && widget.id === "continue-reading"}
          <section aria-labelledby="yours-continue" class="flex flex-col gap-3">
            <div class="flex items-center justify-between gap-3">
              <h2 id="yours-continue" class="text-sm font-medium text-muted-foreground">{copy.index.yoursContinue}</h2>
              {@render editControls(widget.id)}
            </div>
            <ContinueThreads {quranData} ctx={continueCtx} {locale} continueLabel={copy.shell.jump} />
          </section>
        {:else if widget.visible && widget.id === "recents"}
          <section aria-labelledby="yours-recent" class="flex flex-col gap-3">
            <div class="flex items-center justify-between gap-3">
              <h2 id="yours-recent" class="text-sm font-medium text-muted-foreground">{h.historyTitle}</h2>
              {@render editControls(widget.id)}
            </div>
            <ThreadHistory {quranData} ctx={continueCtx} {locale} limit={recentsLimit} />
          </section>
        {:else if widget.visible && widget.id === "bookmarks"}
          <section aria-labelledby="yours-bookmarks" class="flex flex-col gap-3">
            <div class="flex items-center justify-between gap-3">
              <h2 id="yours-bookmarks" class="text-sm font-medium text-muted-foreground">{copy.nav.bookmarks}</h2>
              <span class="flex items-center gap-3 text-xs tabular-nums text-muted-foreground"
                >{bookmarkCount}{@render editControls(widget.id)}</span
              >
            </div>
            {#if bookmarkCount === 0}
              <OutlineCard class="flex-row items-center gap-4">
                <IconTile tone="brand">
                  <Icon name="bookmark" size={18} />
                </IconTile>
                <p class="text-body text-foreground-secondary">{h.bookmarksEmpty}</p>
              </OutlineCard>
            {:else if bookmarkRows.length > 0}
              <ul class="divide-y divide-border overflow-hidden rounded-card border border-border">
                {#each bookmarkRows as row (row.bookmark.id)}
                  <BookmarkRow
                    copy={rowCopy}
                    bookmark={{ ...row.bookmark, updatedAt: row.bookmark.createdAt }}
                    surahName={row.name}
                    href={row.href}
                    linkAttrs={BOOKMARK_ENTRY}
                    folder={bookmarks.folderById(row.bookmark.folderId) ?? null}
                    noteIcon={row.hasNote}
                    onRemove={() => bookmarks.remove(row.bookmark.id)}
                  />
                {/each}
              </ul>
              <div>
                <a href={publicHref(bookmarksPageHref())} class={actionPill}>
                  {copy.index.yoursViewAll}
                  <Icon name="arrow-right" size={14} />
                </a>
              </div>
            {:else}
              <ul
                class="divide-y divide-border overflow-hidden rounded-card border border-border"
                aria-busy="true"
              >
                <li class="px-4 py-3 sm:px-6"><Skeleton class="h-11 w-full" /></li>
                <li class="px-4 py-3 sm:px-6"><Skeleton class="h-11 w-full" /></li>
              </ul>
            {/if}
          </section>
        {:else if widget.visible && widget.id === "notes"}
          <section aria-labelledby="yours-notes" class="flex flex-col gap-3">
            <div class="flex items-center justify-between gap-3">
              <h2 id="yours-notes" class="text-sm font-medium text-muted-foreground">{h.notesTitle}</h2>
              <span class="flex items-center gap-3 text-xs tabular-nums text-muted-foreground"
                >{reader.noteEntries.length}
                <button
                  type="button"
                  class={actionPill}
                  onclick={() => (view = "notes")}>{reader_notes_view_all(undefined, msgOptions)}</button
                >{@render editControls(widget.id)}</span
              >
            </div>
            {#if notesRows.length === 0}
              <OutlineCard class="flex-row items-center gap-4">
                <IconTile tone="brand">
                  <Icon name="note" size={18} />
                </IconTile>
                <p class="text-sm text-foreground-secondary">{h.notesEmpty}</p>
              </OutlineCard>
            {:else}
              <ul class="divide-y divide-border overflow-hidden rounded-card border border-border">
                {#each notesRows as note (note.key)}
                  <li>
                    <button
                      type="button"
                      class="flex w-full items-start gap-3 px-4 py-3 text-start transition-colors hover:bg-brand/5 sm:px-6"
                      onclick={() => openNote(note)}
                    >
                      <span class="min-w-0 flex-1">
                        <span class="block truncate text-sm font-medium text-foreground"
                          >{quranData?.surahByNum(note.surah)?.name ?? `Surah ${note.surah}`}
                          <span class="font-normal text-muted-foreground"
                            >· {reader_bookmarks_ayah({ ayah: note.ayah }, msgOptions)}</span
                          ></span
                        >
                        <span class="mt-1 block truncate text-xs text-foreground-secondary"
                          >{firstNoteLine(note.text)}</span
                        >
                      </span>
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          </section>
        {:else if widget.visible && widget.id === "most-read"}
          <section aria-labelledby="yours-most-read" class="flex flex-col gap-4">
            <div class="flex items-center justify-between gap-3">
              <h2 id="yours-most-read" class="text-sm font-medium text-muted-foreground">{h.mostReadTitle}</h2>
              {@render editControls(widget.id)}
            </div>
            <ReadingInsights {quranData} {locale} />
            <ReadingGoals {locale} />
          </section>
        {:else if widget.visible && widget.id === "daily-ayah"}
          <section aria-labelledby="yours-daily-ayah" class="flex flex-col gap-3">
            <div class="flex items-center justify-between gap-3">
              <h2 id="yours-daily-ayah" class="text-sm font-medium text-muted-foreground">{h.dailyAyahTitle}</h2>
              {@render editControls(widget.id)}
            </div>
            {#if dailyAyah}
              {const surah = $derived(quranData?.surahByNum(dailyAyah.surah))}
              <OutlineCard class="gap-4">
                <p class="text-sm font-medium text-foreground">
                  {surah?.name ?? `Surah ${dailyAyah.surah}`}
                  <span class="font-normal text-muted-foreground">· {dailyAyah.surah}:{dailyAyah.ayah}</span>
                </p>
                <p class="arabic text-quran-foreground" dir="rtl" lang="ar">
                  {dailyAyah.text}
                </p>
                {#if surah}
                  <div>
                    <a
                      href={publicHref(
                        readerHrefFor(copy.locale, surahAyahPathFor(ARABIC_CTX, surah, dailyAyah.ayah)),
                      )}
                      data-sveltekit-preload-data="hover"
                      class={actionPill}
                    >
                      {h.dailyAyahOpen}
                      <Icon name="arrow-right" size={14} />
                    </a>
                  </div>
                {/if}
              </OutlineCard>
            {:else if dailyAyahLoaded}
              <OutlineCard>
                <p class="text-sm text-muted-foreground">{h.dailyAyahUnavailable}</p>
              </OutlineCard>
            {:else}
              <OutlineCard class="gap-3" aria-busy="true">
                <Skeleton class="h-4 w-32" />
                <Skeleton class="h-12 w-full" />
              </OutlineCard>
            {/if}
          </section>
        {:else if widget.visible && widget.id === "cards"}
          <section aria-labelledby="yours-cards" class="flex flex-col gap-3 lg:col-span-2">
            <div class="flex items-center justify-between gap-3">
              <h2 id="yours-cards" class="text-sm font-medium text-muted-foreground">{h.cards.title}</h2>
              <span class="flex items-center gap-3 text-xs tabular-nums text-muted-foreground"
                >{homeCards.list.length}{@render editControls(widget.id)}</span
              >
            </div>

            {#if undo !== null}
              <Notice tone="info" role="status" title={reader_cards_removed(undefined, msgOptions)}>
                <div class="flex flex-wrap items-center gap-3">
                  {#if undo.failed}
                    <span role="alert" class="text-sm font-medium text-destructive">{h.cards.full}</span>
                  {/if}
                  <Button
                    type="button"
                    bind:ref={undoButton}
                    variant="secondary"
                    size="sm"
                    onclick={undoRemove}
                  >
                    {reader_bookmarks_undo(undefined, msgOptions)}
                  </Button>
                </div>
              </Notice>
            {/if}

            {#if formCard !== null}
              {#key formCard === "new" ? "new" : formCard.id}
                <CardForm
                  quranData={quranData}
                  initial={formCard === "new" ? undefined : formCard}
                  onClose={closeCardForm}
                />
              {/key}
            {:else if homeCards.full}
              <p class="text-sm text-muted-foreground">{h.cards.full}</p>
            {/if}

            {#if homeCards.list.length === 0 && formCard === null}
              <OutlineCard class="gap-4">
                <div class="flex items-center gap-4">
                  <IconTile tone="brand">
                    <Icon name="plus" size={18} />
                  </IconTile>
                  <p class="text-body text-foreground-secondary">{h.cards.empty}</p>
                </div>
                <div>
                  <Button bind:ref={addCardButton} onclick={openAddForm}>{h.cards.add}</Button>
                </div>
              </OutlineCard>
            {:else if homeCards.list.length > 0}
              <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
                {#each homeCards.list as card (card.id)}
                  <CardTile {card} quranData={quranData} menu onEdit={openEditForm} />
                {/each}
              </div>
              {#if formCard === null && homeCards.full === false}
                <div>
                  <Button bind:ref={addCardButton} onclick={openAddForm}>{h.cards.add}</Button>
                </div>
              {/if}
            {/if}
          </section>
        {/if}
      {/each}
      </div>
    {/if}
  </div>
  </TooltipProvider>
</ReaderShell>
