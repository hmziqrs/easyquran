<script lang="ts">
  import IconTile from "@hmziqrs/brand-svelte/components/icon-tile.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import PageIntro from "@hmziqrs/brand-svelte/blocks/site/page-intro.svelte";
  import { Container, Icon } from "#lib/components/index.js";
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { loadQuranData } from "#lib/data/quran-data-client.js";
  import { visibleUrl } from "#lib/reader/visible-url.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
  import { MIN_QUERY_LEN } from "#lib/quran/search/normalize.js";
  import { getSearchCopy } from "#lib/i18n/search-copy.js";
  import { createSearchEngine } from "#lib/search/page/engine.svelte.js";
  import { parseSearchUrl, serializeSearchState } from "#lib/search/page/query-url.js";
  import { resolveDefaultSelection } from "#lib/search/page/selection.js";
  import type { SectionState } from "#lib/search/page/types.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { searchRecents } from "#lib/stores/search-recents.svelte.js";
  import { searchSelection } from "#lib/stores/search-selection.svelte.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import { storageReport } from "#lib/stores/storage-report.svelte.js";

  import NavSuggestions from "./_components/NavSuggestions.svelte";
  import ResultSection from "./_components/ResultSection.svelte";
  import SearchControls from "./_components/SearchControls.svelte";
  import SurahSuggestions from "./_components/SurahSuggestions.svelte";
  import TranslationPicker from "./_components/TranslationPicker.svelte";

  const copy = getSearchCopy();
  const engine = createSearchEngine();

  let quranData = $state<QuranData | null>(null);
  let pickerOpen = $state(false);
  let adoptedSelection = $state(false);
  let lastSelectionKey: string | null = null;

  const committedTooShort = $derived(
    engine.committedQuery.length < MIN_QUERY_LEN && engine.navSuggestions.length === 0,
  );

  const orderedSections = $derived.by(() => {
    void engine.sectionList;
    const byId = new Map(engine.sectionList.map((section) => [section.id, section]));
    const out: SectionState[] = [];
    const arabic = byId.get("arabic");
    if (arabic) out.push(arabic);
    for (const id of searchSelection.ids) {
      const section = byId.get(id);
      if (section && section.kind === "translation") out.push(section);
    }
    return out;
  });

  const selectedChips = $derived(
    searchSelection.ids
      .map((id) => TRANSLATION_CATALOGUE_BY_ID.get(id))
      .filter((entry): entry is NonNullable<typeof entry> => entry !== undefined)
      .map((entry) => ({ id: entry.id, name: entry.translator ?? entry.name })),
  );

  const suggestSourceId = $derived(reader.lastRead?.sourceId ?? "arabic");

  const showRecents = $derived(engine.inputQuery.length === 0 && searchRecents.queries.length > 0);

  onMount(() => {
    const initial = parseSearchUrl(page.url);
    searchSelection.setIds(
      resolveDefaultSelection({
        urlT: initial.t,
        persisted: searchSelection.ids,
        lastReadSourceId: reader.lastRead?.sourceId,
        stackedIds: stackedTranslations.ids,
      }),
    );
    adoptedSelection = true;
    if (initial.q.length > 0) engine.runWhole(initial.q);
    void loadQuranData().then(
      (data) => {
        quranData = data;
      },
      () => undefined,
    );
    storageReport.hydrate();
    return () => engine.dispose();
  });

  $effect(() => {
    if (!adoptedSelection) return;
    const ids = searchSelection.ids;
    const key = ids.join(",");
    if (lastSelectionKey === null) {
      lastSelectionKey = key;
      return;
    }
    if (key === lastSelectionKey) return;
    lastSelectionKey = key;
    if (engine.committedQuery.length >= MIN_QUERY_LEN) engine.run(engine.committedQuery);
  });

  $effect(() => {
    void storageReport.artifacts;
    engine.onArtifactsChanged();
  });

  $effect(() => {
    if (!adoptedSelection || engine.inputQuery.trim() !== engine.committedQuery) return;
    // why: kit 3 writes shallow state to page.shallow.url, not page.url, and may dispose before pathname resets.
    const url = visibleUrl(page);
    if (!url.pathname.endsWith("/search")) return;
    const next = serializeSearchState(engine.committedQuery, searchSelection.ids);
    if (next === url.search) return;
    goto(`${url.pathname}${next}`, { state: page.state, shallow: true, replace: true }).catch(
      () => {},
    );
  });

  function togglePicker(): void {
    pickerOpen = !pickerOpen;
  }
</script>

<svelte:head>
  <title>{copy.title} · EasyQuran</title>
  <meta name="robots" content="noindex, follow" />
</svelte:head>

<div lang={copy.locale} dir={copy.direction}>
  <Container class="px-4 py-8 sm:px-6 md:py-12 lg:px-8">
    <div class="flex max-w-[46rem] flex-col gap-6">
      <PageIntro title={copy.title} size="title" />

      <SearchControls
        {copy}
        query={engine.inputQuery}
        searching={engine.searching}
        selected={selectedChips}
        {pickerOpen}
        onQuery={(value) => engine.run(value)}
        onRemove={(id) => searchSelection.remove(id)}
        onTogglePicker={togglePicker}
      />

      {#if pickerOpen}
        <TranslationPicker {copy} />
      {/if}

      {#if showRecents}
        <section aria-label={copy.recentsHeading} class="flex flex-col gap-3">
          <div class="flex items-center justify-between gap-3">
            <h2 class="text-sm font-medium text-muted-foreground">{copy.recentsHeading}</h2>
            <div class="flex items-center gap-3">
              <button
                type="button"
                onclick={() => searchRecents.setPaused(!searchRecents.paused)}
                class="text-xs font-medium text-muted-foreground underline-offset-4 transition-colors hover:text-foreground hover:underline"
              >
                {searchRecents.paused ? copy.recentsResume : copy.recentsPause}
              </button>
              <button
                type="button"
                onclick={() => searchRecents.clear()}
                class="text-xs font-medium text-muted-foreground underline-offset-4 transition-colors hover:text-foreground hover:underline"
              >
                {copy.recentsClear}
              </button>
            </div>
          </div>
          <div class="flex flex-wrap gap-2">
            {#each searchRecents.queries as q (q)}
              <button
                type="button"
                onclick={() => engine.runWhole(q)}
                class="inline-flex h-9 items-center rounded-control border border-border px-3 text-sm text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground"
              >
                {q}
              </button>
            {/each}
          </div>
        </section>
      {/if}

      <NavSuggestions
        {copy}
        matches={engine.navSuggestions}
        {quranData}
        sourceId={suggestSourceId}
      />

      <SurahSuggestions
        {copy}
        suggestions={engine.surahSuggestions}
        {quranData}
        sourceId={suggestSourceId}
      />

      <div class="flex flex-col gap-6" aria-label={copy.resultsLabel}>
        {#if committedTooShort}
          <OutlineCard class="flex-row items-center gap-4">
            <IconTile tone="brand">
              <Icon name="search" size={18} />
            </IconTile>
            {#if engine.inputQuery.length === 0}
              <p class="text-sm text-muted-foreground">{copy.emptyIdle}</p>
            {:else}
              <p class="text-sm text-muted-foreground">{copy.tooShort}</p>
            {/if}
          </OutlineCard>
        {:else if orderedSections.length === 0}
          <OutlineCard class="flex-row items-center gap-4">
            <IconTile tone="brand">
              <Icon name="search" size={18} />
            </IconTile>
            <p class="text-sm text-muted-foreground">{copy.pickPrompt}</p>
          </OutlineCard>
        {:else}
          {#each orderedSections as section (section.id)}
            <ResultSection
              {section}
              {copy}
              {quranData}
              onRetry={(sectionId) => engine.retry(sectionId)}
              onLoadMore={(sectionId) => engine.loadMore(sectionId)}
            />
          {/each}
        {/if}
      </div>
    </div>
  </Container>
</div>
