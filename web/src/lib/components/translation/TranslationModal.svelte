<script lang="ts">
  import { Dialog } from "bits-ui";
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { translationSegmentsFromId } from "#lib/data/quran.js";
  import { STACKED_MAX_EXTRAS, type TranslationCatalogueEntry } from "#lib/data/quran-types.js";
  import { withMoreParam } from "#lib/reader/more-param.js";
  import { visibleUrl } from "#lib/reader/visible-url.js";
  import {
    TRANSLATION_CATALOGUE,
    TRANSLATION_CATALOGUE_BY_ID,
    flagFor,
    nativeNameFor,
  } from "#lib/quran/catalogue.js";
  import {
    groupTranslationAuthors,
    translationAuthorKey,
    translationProvenanceRank,
  } from "#lib/quran/translation-groups.js";
  import { isTafsirTranslation } from "#lib/quran/text-marks.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import { storageReport } from "#lib/stores/storage-report.svelte.js";
  import { translationRecents } from "#lib/stores/translation-recents.svelte.js";
  import { hasFootnotes } from "#lib/data/footnotes.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import {
    reader_tooltip_offline,
    reader_tooltip_offline_downloaded,
    reader_tooltip_offline_needs_internet,
    reader_translations_commentary,
    reader_translations_no_notes,
    reader_translations_notes,
    reader_translations_recent,
    reader_translations_with_notes,
  } from "#lib/i18n/m/reader.js";
  import { Icon } from "#lib/components/icon/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { hrefFor, liveReaderPosition } from "#lib/reader/translation-nav.js";
  import type { ReadPick } from "#lib/reader/reading-flow.js";
  import { cn } from "#lib/utils.js";
  import { translationMatchesQuery } from "./translation-search";
  import { detectCountries, languagePriority } from "./translation-region";
  import {
    buildLanguageGroups,
    compareRailGroups,
    languageCollator,
    type AuthorGroup,
  } from "./translation-modal-helpers";
  import LanguageRail from "./LanguageRail.svelte";
  import SelectedTranslationsBar from "./SelectedTranslationsBar.svelte";
  import StackedLaneSettings from "./StackedLaneSettings.svelte";
  import TranslationRow from "./TranslationRow.svelte";

  let {
    open = $bindable(false),
    readPick = null,
    onStackChanged = null,
    applyChange = (change) => change(),
  }: {
    open?: boolean;
    readPick?: ReadPick | null;
    onStackChanged?: (() => void) | null;
    applyChange?: (change: () => void) => void;
  } = $props();

  let stackDirty = false;
  let settingsOpen = $state(false);
  let searchInput = $state<HTMLInputElement | null>(null);
  let searchQuery = $state("");
  let railCode = $state<string | null>(null);
  let mobilePane = $state(false);
  let notesOnly = $state(false);
  let content = $state<HTMLElement | null>(null);
  let keyboardFrame = $state.raw<{ height: number; top: number } | null>(null);
  let expandedAuthors = new SvelteSet<string>();
  let priorityCodes = $state.raw<string[]>(languagePriority([], []));

  const picking = $derived(readPick !== null);

  const quickRows = $derived(
    (readPick?.quick ?? []).flatMap((id) => {
      const entry = TRANSLATION_CATALOGUE_BY_ID.get(id);
      if (!entry || isTafsirTranslation(entry.id)) return [];
      return [entry];
    }),
  );

  const catalogue = $derived(
    notesOnly ? TRANSLATION_CATALOGUE.filter((t) => hasFootnotes(t.id)) : TRANSLATION_CATALOGUE,
  );
  const commentaryRows = $derived(catalogue.filter((t) => isTafsirTranslation(t.id)));

  const copy = getReaderUiCopy();
  const recentLabel = reader_translations_recent(undefined, { locale: copy.locale });
  const commentaryLabel = reader_translations_commentary(undefined, { locale: copy.locale });
  const withNotesLabel = reader_translations_with_notes(undefined, { locale: copy.locale });
  const notesLabel = reader_translations_notes(undefined, { locale: copy.locale });
  const noNotesLabel = reader_translations_no_notes(undefined, { locale: copy.locale });
  const offlineLabel = reader_tooltip_offline(undefined, { locale: copy.locale });
  const downloadedLabel = reader_tooltip_offline_downloaded(undefined, { locale: copy.locale });
  const needsInternetLabel = reader_tooltip_offline_needs_internet(undefined, {
    locale: copy.locale,
  });

  function recordUse(id: string): void {
    const entry = TRANSLATION_CATALOGUE_BY_ID.get(id);
    translationRecents.record(
      id,
      Date.now(),
      entry === undefined ? undefined : translationAuthorKey(entry),
    );
  }

  function pick(id: string): void {
    recordUse(id);
    readPick?.onPick(id);
    open = false;
  }

  $effect(() => {
    if (!open) {
      searchQuery = "";
      railCode = null;
      mobilePane = false;
      settingsOpen = false;
      notesOnly = false;
      expandedAuthors.clear();
    }
  });

  $effect(() => {
    if (open || !stackDirty) return;
    stackDirty = false;
    onStackChanged?.();
  });

  onMount(() => {
    priorityCodes = languagePriority(navigator.languages, detectCountries());
  });

  $effect(() => {
    if (!open || railCode !== null) return;
    const anchorId = readPick?.current ?? selectedIds[0] ?? null;
    const anchorEntry = anchorId !== null ? TRANSLATION_CATALOGUE_BY_ID.get(anchorId) : undefined;
    railCode = anchorEntry?.languageCode ?? defaultLanguage();
  });

  function defaultLanguage(): string | null {
    for (const code of priorityCodes) {
      if (languages.some((l) => l.code === code)) return code;
    }
    return languages[0]?.code ?? null;
  }

  const position = $derived.by(() => {
    if (!open) return null;
    return liveReaderPosition(page.url);
  });
  const selectedIds = $derived(stackedTranslations.ids);
  const isFull = $derived(selectedIds.length >= STACKED_MAX_EXTRAS);
  const searchActive = $derived(searchQuery.trim().length > 0);

  const matches = $derived.by(() => {
    const q = searchQuery.trim();
    if (!q) return catalogue;
    return catalogue.filter(
      (t) =>
        !isTafsirTranslation(t.id) &&
        translationMatchesQuery(q, {
          name: t.name,
          translator: t.translator,
          language: t.language,
          languageCode: t.languageCode,
          country: flagFor(t.languageCode).country,
          autonym: nativeNameFor(t.languageCode),
        }),
    );
  });

  const languages = $derived(
    buildLanguageGroups(searchActive ? matches : catalogue).sort((a, b) =>
      compareRailGroups(a, b, priorityCodes),
    ),
  );

  const activeGroup = $derived.by(() => {
    if (railCode !== null) {
      const group = languages.find((l) => l.code === railCode);
      if (group) return group;
    }
    return languages[0];
  });

  $effect(() => {
    if (!open || activeGroup === undefined) return;
    const row = document.querySelector<HTMLElement>(
      `[data-language-option="${CSS.escape(activeGroup.language)}"]`,
    );
    // why: jsdom does not implement Element.prototype.scrollIntoView.
    if (row !== null && "scrollIntoView" in row) {
      row.scrollIntoView({ block: "nearest" });
    }
  });

  const searchRows = $derived.by(() => {
    if (!searchActive) return [];
    return [...matches].sort(
      (a, b) =>
        languageCollator.compare(a.language, b.language) ||
        languageCollator.compare(a.name, b.name),
    );
  });

  const searchGroups = $derived(
    groupTranslationAuthors(searchRows).map((g) => orderAuthorGroup(g.key, g.variants)),
  );

  function recencyRank(id: string): number {
    const rank = translationRecents.rankOf(id);
    return rank === -1 ? Number.MAX_SAFE_INTEGER : rank;
  }

  function rowRecentLabel(id: string): string | undefined {
    return translationRecents.rankOf(id) !== -1 ? recentLabel : undefined;
  }

  const activeEntries = $derived.by(() => {
    const entries = activeGroup?.entries ?? [];
    return entries
      .filter((t) => !isTafsirTranslation(t.id))
      .sort((a, b) => recencyRank(a.id) - recencyRank(b.id));
  });

  const activeGroups = $derived(
    groupTranslationAuthors(activeEntries).map((g) => orderAuthorGroup(g.key, g.variants)),
  );

  function isSelected(id: string): boolean {
    if (picking) return id === readPick?.current;
    return selectedIds.includes(id);
  }

  function compareRepresentatives(
    key: string,
    a: TranslationCatalogueEntry,
    b: TranslationCatalogueEntry,
  ): number {
    const selectedDelta = Number(isSelected(b.id)) - Number(isSelected(a.id));
    if (selectedDelta !== 0) return selectedDelta;
    const recencyDelta = recencyRank(a.id) - recencyRank(b.id);
    if (recencyDelta !== 0) return recencyDelta;
    const remembered = translationRecents.authorVariant(key);
    if (remembered !== undefined) {
      if (a.id === remembered) return -1;
      if (b.id === remembered) return 1;
    }
    return translationProvenanceRank(a.id) - translationProvenanceRank(b.id);
  }

  function orderAuthorGroup(
    key: string,
    variants: readonly TranslationCatalogueEntry[],
  ): AuthorGroup {
    const [head, ...tail] = variants;
    if (head === undefined) throw new Error(`[translations] empty author group ${key}`);
    if (tail.length === 0) return { key, representative: head, rest: [] };
    let best = 0;
    let bestEntry = head;
    for (let i = 1; i < variants.length; i += 1) {
      const candidate = variants[i];
      if (candidate !== undefined && compareRepresentatives(key, candidate, bestEntry) < 0) {
        best = i;
        bestEntry = candidate;
      }
    }
    return {
      key,
      representative: bestEntry,
      rest: variants.filter((_, i) => i !== best),
    };
  }

  function toggleAuthorSources(key: string): void {
    if (expandedAuthors.has(key)) expandedAuthors.delete(key);
    else expandedAuthors.add(key);
  }

  const commentaryVisible = $derived.by(() => {
    if (picking || searchActive || activeGroup === undefined) return false;
    return commentaryRows.some((t) => t.language === activeGroup.language);
  });

  const selectedRows = $derived.by(() => {
    const rows: TranslationCatalogueEntry[] = [];
    for (const id of selectedIds) {
      const found = TRANSLATION_CATALOGUE_BY_ID.get(id);
      if (found) rows.push(found);
    }
    return rows;
  });

  const languagesInUse = $derived.by(() => {
    const ids = picking ? [readPick?.current] : selectedIds;
    const inUse = new Set<string>();
    for (const id of ids) {
      const entry = id ? TRANSLATION_CATALOGUE_BY_ID.get(id) : undefined;
      if (entry) inUse.add(entry.languageCode);
    }
    return inUse;
  });

  const paneVisible = $derived(mobilePane || searchActive);
  const nothingWithNotes = $derived(!searchActive && languages.length === 0);
  const backVisible = $derived(settingsOpen || paneVisible);

  function toggleNotesOnly(): void {
    notesOnly = !notesOnly;
    if (!languages.some((l) => l.code === railCode)) mobilePane = false;
  }

  function notesLabelFor(id: string): string | undefined {
    return hasFootnotes(id) ? notesLabel : undefined;
  }

  function goBack(): void {
    if (settingsOpen) {
      settingsOpen = false;
      return;
    }
    backToRail();
  }

  $effect(() => {
    const viewport = window.visualViewport;
    if (!open || !viewport) return;
    const measure = (): void => {
      const covered = window.innerHeight - viewport.height;
      const keyboardOpen = viewport.scale === 1 && covered > 120 && window.innerWidth < 768;
      keyboardFrame = keyboardOpen ? { height: viewport.height, top: viewport.offsetTop } : null;
    };
    measure();
    viewport.addEventListener("resize", measure);
    viewport.addEventListener("scroll", measure);
    return () => {
      viewport.removeEventListener("resize", measure);
      viewport.removeEventListener("scroll", measure);
      keyboardFrame = null;
    };
  });

  const cachedIds = $derived(new Set(storageReport.artifacts.map((artifact) => artifact.id)));
  $effect(() => {
    if (open) storageReport.hydrate();
  });

  function syncUrl(): void {
    void goto(withMoreParam(visibleUrl(page), stackedTranslations.ids), {
      state: page.state,
      shallow: true,
      replace: true,
    });
  }

  function changeStack(change: () => void): void {
    applyChange(() => {
      change();
      syncUrl();
      stackDirty = true;
    });
  }

  function toggle(id: string): void {
    const wasSelected = selectedIds.includes(id);
    changeStack(() => {
      stackedTranslations.toggle(id);
      if (wasSelected) return;
      stackedTranslations.setEnabled(true);
      recordUse(id);
    });
  }

  function toggleEnabled(): void {
    applyChange(() => {
      stackedTranslations.toggleEnabled();
      stackDirty = true;
    });
  }

  function reorder(id: string, delta: -1 | 1): void {
    changeStack(() => stackedTranslations.reorder(id, delta));
  }

  function remove(id: string): void {
    changeStack(() => stackedTranslations.remove(id));
  }

  function clear(): void {
    changeStack(() => stackedTranslations.clear());
  }

  function rowHref(entry: TranslationCatalogueEntry): `/${string}` | null {
    if (picking || isTafsirTranslation(entry.id)) return null;
    const seg = translationSegmentsFromId(entry.id);
    return hrefFor(position, { id: entry.id, lang: seg.lang, translator: seg.translator });
  }

  function selectLanguage(code: string): void {
    railCode = code;
    mobilePane = true;
  }

  function keySelectLanguage(code: string): void {
    railCode = code;
  }

  function backToRail(): void {
    if (searchActive) searchQuery = "";
    mobilePane = false;
  }

  function closeModal(): void {
    open = false;
  }

  function onOpenAutoFocus(event: Event): void {
    if (!("matchMedia" in window)) return;
    const desktop = window.matchMedia("(min-width: 768px)").matches;
    const target = desktop ? searchInput : content;
    if (target === null) return;
    event.preventDefault();
    target.focus();
  }

  function onSearchInput(event: Event): void {
    searchQuery = (event.currentTarget as HTMLInputElement).value;
    if (settingsOpen) settingsOpen = false;
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay
      class="fixed inset-0 z-50 bg-background/60 backdrop-blur-sm data-[state=open]:animate-in data-[state=open]:fade-in-0"
    />
    <Dialog.Content
      {onOpenAutoFocus}
      bind:ref={content}
      tabindex={-1}
      style={keyboardFrame ? `height:${keyboardFrame.height}px;top:${keyboardFrame.top}px` : undefined}
      class="fixed inset-0 z-50 flex h-dvh w-full flex-col overflow-hidden bg-popover bg-clip-padding pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] ps-[env(safe-area-inset-left)] pe-[env(safe-area-inset-right)] text-foreground outline-none data-[state=open]:animate-in data-[state=open]:fade-in-0 md:inset-auto md:left-1/2 md:top-1/2 md:h-[min(720px,86vh)] md:w-[min(94vw,880px)] md:-translate-x-1/2 md:-translate-y-1/2 md:rounded-card md:border md:border-border md:pt-0"
    >
      <TooltipProvider delayDuration={400}>
        <div class="flex flex-none flex-col gap-3 px-4 py-4 md:px-6">
          <div class="flex items-center justify-between gap-3">
            <Dialog.Title class="text-lg font-medium text-foreground">
              {picking ? copy.shell.readingTranslationPick : copy.stacked.title}
            </Dialog.Title>
            <Dialog.Description class="sr-only">{copy.translations.description}</Dialog.Description>
            <Tooltip>
              <TooltipTrigger>
                {#snippet child({ props })}
                  <button
                    {...props}
                    type="button"
                    onclick={closeModal}
                    aria-label={copy.translations.close}
                    class="-me-1 hidden size-9 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-foreground/[0.04] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:flex"
                  >
                    <Icon name="x" size={16} />
                  </button>
                {/snippet}
              </TooltipTrigger>
              <TooltipContent>{copy.translations.close}</TooltipContent>
            </Tooltip>
          </div>

          <div class="flex items-center gap-2">
          <div
            class="flex h-11 min-w-0 flex-1 items-center gap-2 rounded-control border border-border bg-transparent px-3 transition-colors focus-within:border-border-strong focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-focus-ring"
          >
            <Icon name="search" size={15} class="flex-none text-muted-foreground" />
            <input
              bind:this={searchInput}
              type="search"
              value={searchQuery}
              oninput={onSearchInput}
              placeholder={copy.stacked.searchPlaceholder}
              aria-label={copy.stacked.searchPlaceholder}
              class="h-auto min-w-0 flex-1 border-0 bg-transparent px-0 py-0 text-base text-foreground shadow-none outline-none placeholder:text-muted-foreground focus-visible:outline-none md:text-sm [&::-webkit-search-cancel-button]:hidden"
            />
            {#if searchQuery !== ""}
              <Tooltip>
                <TooltipTrigger>
                  {#snippet child({ props })}
                    <button
                      {...props}
                      type="button"
                      onclick={() => (searchQuery = "")}
                      aria-label={copy.sidebar.clearSearch}
                      class="relative flex size-8 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control-inner text-muted-foreground transition-colors before:absolute before:-inset-2 before:content-[''] hover:bg-foreground/[0.04] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                    >
                      <Icon name="x" size={13} />
                    </button>
                  {/snippet}
                </TooltipTrigger>
                <TooltipContent>{copy.sidebar.clearSearch}</TooltipContent>
              </Tooltip>
            {/if}
          </div>
            <button
              type="button"
              data-notes-filter
              aria-pressed={notesOnly}
              onclick={toggleNotesOnly}
              class={cn(
                "flex h-11 flex-none cursor-pointer touch-manipulation items-center rounded-control border px-3 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
                notesOnly
                  ? "border-brand bg-brand/10 text-brand-ink dark:bg-brand/20"
                  : "border-border bg-transparent text-foreground-secondary hover:border-border-strong hover:text-foreground",
              )}
            >
              {withNotesLabel}
            </button>
          </div>

          <div class={cn("contents", keyboardFrame && "hidden")}>
          <SelectedTranslationsBar
            {picking}
            {quickRows}
            currentPick={readPick?.current}
            {selectedRows}
            {selectedIds}
            {copy}
            bind:settingsOpen
            onPick={pick}
            onToggleEnabled={toggleEnabled}
            onReorder={reorder}
            onRemove={remove}
            onClear={clear}
          />
          </div>
        </div>

        {#if settingsOpen && !picking && selectedRows.length > 0}
          <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain border-t border-border p-4 md:p-6">
            <div class="mx-auto max-w-lg rounded-card border border-border p-4 md:p-6">
              <StackedLaneSettings />
            </div>
          </div>
        {:else if nothingWithNotes}
          <p class="min-h-0 flex-1 border-t border-border px-4 py-8 text-sm text-muted-foreground" role="status">
            {noNotesLabel}
          </p>
        {:else}
        <div
          class="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] overflow-hidden border-t border-border md:grid-cols-[240px_minmax(0,1fr)]"
        >
          <LanguageRail
            {languages}
            activeCode={activeGroup?.code}
            {paneVisible}
            {languagesInUse}
            {priorityCodes}
            label={copy.translations.languagesLabel}
            onSelect={selectLanguage}
            onKeySelect={keySelectLanguage}
          />

          <section
            data-language-pane
            class={cn(
              "min-h-0 flex-1 touch-manipulation flex-col overflow-x-hidden overflow-y-auto overscroll-contain md:col-start-2 md:flex",
              paneVisible ? "flex" : "hidden",
            )}
          >
            {#if searchActive}
              <div
                class="sticky top-0 z-10 flex h-12 flex-none items-center gap-2 border-b border-border bg-popover px-4"
              >
                <p data-results-count class="text-xs font-medium text-muted-foreground">
                  {copy.translations.results(matches.length)}
                </p>
              </div>
              {#if matches.length === 0}
                <p class="px-4 py-8 text-sm text-muted-foreground" role="status">
                  {copy.translations.noMatches}
                </p>
              {:else}
                <ul class="flex flex-col gap-1 p-2">
                  {#each searchGroups as group (group.key)}
                    {const repChecked = $derived(isSelected(group.representative.id))}
                    <TranslationRow
                      entry={group.representative}
                      withLanguage={true}
                      notesLabel={notesLabelFor(group.representative.id)}
                      list="search"
                      {picking}
                      checked={repChecked}
                      disabled={!picking && isFull && !repChecked}
                      href={rowHref(group.representative)}
                      cached={cachedIds.has(group.representative.id)}
                      {copy}
                      {offlineLabel}
                      {downloadedLabel}
                      {needsInternetLabel}
                      sources={group.rest.length > 0
                        ? {
                            key: group.key,
                            count: group.rest.length + 1,
                            expanded: expandedAuthors.has(group.key),
                          }
                        : undefined}
                      onPick={pick}
                      onToggle={toggle}
                      onToggleSources={toggleAuthorSources}
                      onNavigate={closeModal}
                    />
                    {#if group.rest.length > 0 && expandedAuthors.has(group.key)}
                      {#each group.rest as variant (variant.id)}
                        {const variantChecked = $derived(isSelected(variant.id))}
                        <TranslationRow
                          entry={variant}
                          withLanguage={true}
                          notesLabel={notesLabelFor(variant.id)}
                          list="variant"
                          {picking}
                          checked={variantChecked}
                          disabled={!picking && isFull && !variantChecked}
                          href={rowHref(variant)}
                          cached={cachedIds.has(variant.id)}
                          {copy}
                          {offlineLabel}
                          {downloadedLabel}
                          {needsInternetLabel}
                          onPick={pick}
                          onToggle={toggle}
                          onToggleSources={toggleAuthorSources}
                          onNavigate={closeModal}
                        />
                      {/each}
                    {/if}
                  {/each}
                </ul>
              {/if}
            {:else if activeGroup}
              <div
                class="sticky top-0 z-10 flex h-12 flex-none items-center gap-2 border-b border-border bg-popover px-4 md:hidden"
              >
                <span class="flex-none text-base leading-none" aria-hidden="true">{activeGroup.flag}</span>
                <p data-pane-language class="min-w-0 truncate text-sm font-medium text-foreground">
                  {activeGroup.language}
                </p>
              </div>
              <ul class="flex flex-col gap-1 p-2">
                {#each activeGroups as group (group.key)}
                  {const repChecked = $derived(isSelected(group.representative.id))}
                  <TranslationRow
                    entry={group.representative}
                    withLanguage={false}
                    list="rail"
                    {picking}
                    checked={repChecked}
                    disabled={!picking && isFull && !repChecked}
                    href={rowHref(group.representative)}
                    cached={cachedIds.has(group.representative.id)}
                    {copy}
                    {offlineLabel}
                    {downloadedLabel}
                    {needsInternetLabel}
                    recentLabel={rowRecentLabel(group.representative.id)}
                    notesLabel={notesLabelFor(group.representative.id)}
                    sources={group.rest.length > 0
                      ? {
                          key: group.key,
                          count: group.rest.length + 1,
                          expanded: expandedAuthors.has(group.key),
                        }
                      : undefined}
                    onPick={pick}
                    onToggle={toggle}
                    onToggleSources={toggleAuthorSources}
                    onNavigate={closeModal}
                  />
                  {#if group.rest.length > 0 && expandedAuthors.has(group.key)}
                    {#each group.rest as variant (variant.id)}
                      {const variantChecked = $derived(isSelected(variant.id))}
                      <TranslationRow
                        entry={variant}
                        withLanguage={false}
                        list="variant"
                        {picking}
                        checked={variantChecked}
                        disabled={!picking && isFull && !variantChecked}
                        href={rowHref(variant)}
                        cached={cachedIds.has(variant.id)}
                        {copy}
                        {offlineLabel}
                        {downloadedLabel}
                        {needsInternetLabel}
                        recentLabel={rowRecentLabel(variant.id)}
                        notesLabel={notesLabelFor(variant.id)}
                        onPick={pick}
                        onToggle={toggle}
                        onToggleSources={toggleAuthorSources}
                        onNavigate={closeModal}
                      />
                    {/each}
                  {/if}
                {/each}
              </ul>
              {#if commentaryVisible}
                <section data-commentary-group class="flex-none border-t border-border px-2 py-2">
                  <h4 class="px-3 pt-2 pb-1 text-xs font-medium text-muted-foreground">
                    {commentaryLabel}
                  </h4>
                  <ul class="flex flex-col gap-1">
                    {#each commentaryRows as entry (entry.id)}
                      {const checked = $derived(isSelected(entry.id))}
                      <TranslationRow
                        {entry}
                        withLanguage={false}
                        list="tafsir"
                        {picking}
                        {checked}
                        disabled={!picking && isFull && !checked}
                        href={rowHref(entry)}
                        cached={cachedIds.has(entry.id)}
                        {copy}
                        {offlineLabel}
                        {downloadedLabel}
                        {needsInternetLabel}
                        recentLabel={rowRecentLabel(entry.id)}
                        notesLabel={notesLabelFor(entry.id)}
                        onPick={pick}
                        onToggle={toggle}
                        onToggleSources={toggleAuthorSources}
                        onNavigate={closeModal}
                      />
                    {/each}
                  </ul>
                </section>
              {/if}
            {/if}
          </section>
        </div>
        {/if}

        <div
          class="flex flex-none items-center justify-between gap-3 border-t border-border px-4 py-3 md:hidden"
        >
          {#if backVisible}
            <button
              type="button"
              data-back
              onclick={goBack}
              aria-label={copy.translations.back}
              class="flex h-11 flex-none cursor-pointer touch-manipulation items-center gap-2 rounded-control border border-border px-4 text-sm font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
            >
              <Icon name="arrow-right" size={14} class="rotate-180" />
              {copy.translations.back}
            </button>
          {/if}
          <p data-cap-note class="min-w-0 flex-1 text-xs text-muted-foreground">
            {#if picking}
              {copy.shell.readingPickNote}
            {:else if isFull}
              {copy.stacked.full(STACKED_MAX_EXTRAS)}
            {:else if !stackedTranslations.enabled}
              {copy.stacked.hiddenNote}
            {:else}
              {copy.translations.capNote(STACKED_MAX_EXTRAS)}
            {/if}
          </p>
          <button
            type="button"
            data-done
            onclick={closeModal}
            class="flex h-11 flex-none cursor-pointer touch-manipulation items-center rounded-control bg-primary px-6 text-sm font-medium text-primary-foreground transition-colors hover:bg-primary-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:hidden"
          >
            {copy.translations.done}
          </button>
        </div>
      </TooltipProvider>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
