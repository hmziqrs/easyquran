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
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import {
    reader_tooltip_offline,
    reader_tooltip_offline_downloaded,
    reader_tooltip_offline_needs_internet,
    reader_translations_commentary,
    reader_translations_recent,
  } from "#lib/i18n/m/reader.js";
  import { Icon } from "#lib/components/icon/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";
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

  const RECENT_GROUP_MAX = 5;

  let {
    open = $bindable(false),
    readPick = null,
    onStackChanged = null,
  }: {
    open?: boolean;
    readPick?: ReadPick | null;
    onStackChanged?: (() => void) | null;
  } = $props();

  let stackDirty = false;
  let settingsOpen = $state(false);
  let searchInput = $state<HTMLInputElement | null>(null);
  let searchQuery = $state("");
  let railCode = $state<string | null>(null);
  let mobilePane = $state(false);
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

  const recentRows = $derived.by(() => {
    const seen = new Set<string>();
    const rows: TranslationCatalogueEntry[] = [];
    for (const id of translationRecents.ids) {
      if (rows.length >= RECENT_GROUP_MAX) break;
      const entry = TRANSLATION_CATALOGUE_BY_ID.get(id);
      if (!entry || isTafsirTranslation(entry.id)) continue;
      const key = translationAuthorKey(entry);
      if (seen.has(key)) continue;
      seen.add(key);
      rows.push(entry);
    }
    return rows;
  });

  const commentaryRows = $derived(TRANSLATION_CATALOGUE.filter((t) => isTafsirTranslation(t.id)));

  const copy = getReaderUiCopy();
  const recentLabel = reader_translations_recent(undefined, { locale: copy.locale });
  const commentaryLabel = reader_translations_commentary(undefined, { locale: copy.locale });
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
    if (!q) return TRANSLATION_CATALOGUE;
    return TRANSLATION_CATALOGUE.filter(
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
    buildLanguageGroups(searchActive ? matches : TRANSLATION_CATALOGUE).sort((a, b) =>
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
    for (let i = 1; i < variants.length; i += 1) {
      if (compareRepresentatives(key, variants[i]!, variants[best]!) < 0) best = i;
    }
    return {
      key,
      representative: variants[best]!,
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

  const paneRowCount = $derived(
    activeEntries.length + (commentaryVisible ? commentaryRows.length : 0),
  );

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

  function toggle(id: string): void {
    const wasSelected = selectedIds.includes(id);
    stackedTranslations.toggle(id);
    if (!wasSelected) {
      stackedTranslations.setEnabled(true);
      recordUse(id);
    }
    syncUrl();
    stackDirty = true;
  }

  function toggleEnabled(): void {
    stackedTranslations.toggleEnabled();
    stackDirty = true;
  }

  function reorder(id: string, delta: -1 | 1): void {
    stackedTranslations.reorder(id, delta);
    syncUrl();
    stackDirty = true;
  }

  function remove(id: string): void {
    stackedTranslations.remove(id);
    syncUrl();
    stackDirty = true;
  }

  function clear(): void {
    stackedTranslations.clear();
    syncUrl();
    stackDirty = true;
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
    if (window.matchMedia("(min-width: 768px)").matches && searchInput !== null) {
      event.preventDefault();
      searchInput.focus();
    }
  }

  function onSearchInput(event: Event): void {
    // SAFETY: bound only to the modal's <input type="search">.
    searchQuery = (event.currentTarget as HTMLInputElement).value;
    if (settingsOpen) settingsOpen = false;
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay
      class="fixed inset-0 z-50 bg-black/50 data-[state=open]:animate-in data-[state=open]:fade-in-0"
    />
    <Dialog.Content
      {onOpenAutoFocus}
      class="fixed inset-0 z-50 flex h-dvh w-full flex-col overflow-hidden bg-background bg-clip-padding pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] ps-[env(safe-area-inset-left)] pe-[env(safe-area-inset-right)] text-foreground shadow-lg data-[state=open]:animate-in data-[state=open]:fade-in-0 max-md:data-[state=open]:slide-in-from-bottom-6 md:inset-auto md:left-1/2 md:top-1/2 md:h-[min(720px,86vh)] md:w-[min(94vw,880px)] md:-translate-x-1/2 md:-translate-y-1/2 md:rounded-xl md:border md:border-border md:pt-0 md:data-[state=open]:zoom-in-95"
    >
      <TooltipProvider delayDuration={400}>
        <div class="flex flex-none flex-col gap-3 px-4 py-4 md:px-6">
          <div class="flex items-center justify-between gap-3">
            <Dialog.Title class="text-lg font-medium leading-tight text-foreground">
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
                    class="-me-2 hidden h-11 w-11 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-foreground/[0.04] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:flex"
                  >
                    <Icon name="x" size={16} />
                  </button>
                {/snippet}
              </TooltipTrigger>
              <TooltipContent>{copy.translations.close}</TooltipContent>
            </Tooltip>
          </div>

          <div
            class="flex h-11 items-center gap-2 rounded-control border border-border bg-transparent px-3 transition-colors focus-within:border-border-strong focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-focus-ring"
          >
            <Icon name="search" size={15} class="flex-none text-muted-foreground" />
            <input
              bind:this={searchInput}
              type="search"
              value={searchQuery}
              oninput={onSearchInput}
              placeholder={copy.stacked.searchPlaceholder}
              aria-label={copy.stacked.searchPlaceholder}
              class="h-auto flex-1 border-0 bg-transparent px-0 py-0 text-base text-foreground shadow-none outline-none placeholder:text-muted-foreground focus-visible:outline-none md:text-sm [&::-webkit-search-cancel-button]:hidden"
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
                      class="relative flex h-8 w-8 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control text-muted-foreground transition-colors before:absolute before:-inset-2 before:content-[''] hover:bg-foreground/[0.04] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                    >
                      <Icon name="x" size={13} />
                    </button>
                  {/snippet}
                </TooltipTrigger>
                <TooltipContent>{copy.sidebar.clearSearch}</TooltipContent>
              </Tooltip>
            {/if}
          </div>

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

        {#if settingsOpen && !picking && selectedRows.length > 0}
          <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain border-t border-border p-4 md:p-6">
            <div class="mx-auto max-w-lg rounded-card border border-border p-4 md:p-6">
              <StackedLaneSettings />
            </div>
          </div>
        {:else}
        <div
          class="grid min-h-0 flex-1 grid-rows-[auto_minmax(0,1fr)] overflow-hidden border-t border-border md:grid-cols-[240px_minmax(0,1fr)]"
        >
          {#if !searchActive && recentRows.length > 0}
            <section
              data-recent-group
              class="row-start-1 flex-none border-b border-border px-2 pb-2 md:col-span-2"
            >
              <h4 class="px-3 pt-3 pb-1 text-xs font-medium uppercase tracking-wider text-muted-foreground">
                {recentLabel}
              </h4>
              <ul class="flex flex-col gap-1">
                {#each recentRows as entry (entry.id)}
                  {@const checked = isSelected(entry.id)}
                  <TranslationRow
                    {entry}
                    withLanguage={true}
                    list="recent"
                    {picking}
                    {checked}
                    disabled={!picking && isFull && !checked}
                    href={rowHref(entry)}
                    cached={cachedIds.has(entry.id)}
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
              </ul>
            </section>
          {/if}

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
              "row-start-2 min-h-0 flex-1 touch-manipulation flex-col overflow-x-hidden overflow-y-auto overscroll-contain md:col-start-2 md:flex",
              paneVisible ? "flex" : "hidden",
            )}
          >
            {#snippet paneBack()}
              <button
                type="button"
                onclick={backToRail}
                aria-label={copy.translations.back}
                class="-ms-2 flex h-11 flex-none cursor-pointer touch-manipulation items-center gap-1 rounded-control px-2 text-sm text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:hidden"
              >
                <Icon name="arrow-right" size={14} class="rotate-180" />
                {copy.translations.back}
              </button>
            {/snippet}

            {#if searchActive}
              <div
                class="sticky top-0 z-10 flex h-12 flex-none items-center gap-2 border-b border-border bg-background px-4"
              >
                {@render paneBack()}
                <p data-results-count class="text-xs font-medium uppercase tracking-wider text-muted-foreground">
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
                    {@const repChecked = isSelected(group.representative.id)}
                    <TranslationRow
                      entry={group.representative}
                      withLanguage={true}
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
                        {@const variantChecked = isSelected(variant.id)}
                        <TranslationRow
                          entry={variant}
                          withLanguage={true}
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
                class="sticky top-0 z-10 flex h-12 flex-none items-center gap-2 border-b border-border bg-background px-4"
              >
                {@render paneBack()}
                <h3 class="text-sm font-medium text-foreground">{activeGroup.language}</h3>
                <span data-results-count class="text-xs tabular-nums text-muted-foreground">
                  {copy.translations.results(paneRowCount)}
                </span>
              </div>
              <ul class="flex flex-col gap-1 p-2">
                {#each activeGroups as group (group.key)}
                  {@const repChecked = isSelected(group.representative.id)}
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
                      {@const variantChecked = isSelected(variant.id)}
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
                  <h4 class="px-3 pt-2 pb-1 text-xs font-medium uppercase tracking-wider text-muted-foreground">
                    {commentaryLabel}
                  </h4>
                  <ul class="flex flex-col gap-1">
                    {#each commentaryRows as entry (entry.id)}
                      {@const checked = isSelected(entry.id)}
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
          class="flex flex-none items-center justify-between gap-3 border-t border-border px-4 py-3 md:px-6"
        >
          <p data-cap-note class="text-xs text-muted-foreground">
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
