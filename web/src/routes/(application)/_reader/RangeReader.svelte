<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import {
    SourceKind,
    globalPagePathFor,
    hizbPathFor,
    juzPathFor,
    routeContextFromParams,
    surahPathFor,
    translationIdFromSegments,
    type SurahLink,
  } from "#lib/data/quran.js";
  import { loadQuranData, peekQuranData } from "#lib/data/quran-data-client.js";
  import { RANGE_COUNTS, RangeKind } from "#lib/data/quran-data.js";
  import { HIZB_COUNT, positionForGlobal } from "#lib/data/mushaf-divisions.js";
  import { trackReaderView } from "#lib/quran/track-view.svelte.js";
  import VerseRow from "./VerseRow.svelte";
  import { keepVisibleVerse, registerTypographyWrapper } from "./typography-change";
  import { stickyNav } from "#lib/stores/sticky-nav.svelte.js";
  import {
    createStackedTranslations,
    erroredFor,
    loadingFor,
    stackedFor,
  } from "./stacked-translations.svelte";
  import { TRANSLATION_CATALOGUE, TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
  import { loadArabicFont } from "#lib/fonts/arabic-fonts.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import { Icon } from "#lib/components/icon/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  // why: the brand barrel pulls Brand -> config/site -> $app/env/public, which breaks this module graph.
  import Bismillah from "#lib/components/brand/Bismillah.svelte";
  import type { Ayah, RangePageData, SurahNormalization } from "#lib/data/quran-types.js";
  import { bodyText } from "#lib/quran/view/source-view.js";
  import { groupRangeAyahs } from "#lib/quran/view/presentation.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import {
    createRangeReaderCoordinator,
    quranWorker,
    rangeRouteKey,
    type RangeDisplaySnapshot,
    type RangeRouteKey,
  } from "#lib/quran/worker-client.js";
  import { ReadChainError } from "#lib/quran/fetch.js";
  import { ayahIndexValidator } from "./range-validate";
  import { resumeThread } from "#lib/reader/resume.js";
  import { parseVerseKey } from "#lib/sessions/schema.js";
  import { revealVerseMarker, trackReaderThread } from "#lib/sessions/reader-thread.svelte.js";
  import ResumePill from "./ResumePill.svelte";

  let { data }: { data: RangePageData } = $props();
  const copy = getReaderUiCopy();

  const RANGE_MAX = {
    page: RANGE_COUNTS[RangeKind.Page],
    juz: RANGE_COUNTS[RangeKind.Juz],
    hizb: HIZB_COUNT,
  } satisfies Record<RangePageData["kind"], number>;

  const coord = createRangeReaderCoordinator();
  let stackedQuranData = $state<Awaited<ReturnType<typeof loadQuranData>> | null>(null);
  const stackedController = createStackedTranslations({
    from: () => data.startGlobal,
    to: () => data.endGlobal,
    validator: () => (stackedQuranData ? ayahIndexValidator(stackedQuranData) : null),
    routeSourceId: () => {
      const lang = page.params.lang;
      const translator = page.params.translator;
      return lang && translator ? translationIdFromSegments(lang, translator) : null;
    },
    catalogue: () => TRANSLATION_CATALOGUE,
    routeKey: () => `${data.kind}:${data.index}`,
  });
  const stackedAnnouncement = $derived.by(() => {
    const st = stackedController.state;
    if (st.order.some((id) => st.status.get(id) === "error")) return copy.stacked.error;
    if (st.order.some((id) => st.status.get(id) === "loading")) return copy.stacked.loading;
    return "";
  });
  $effect(() => stackedController.sync());
  $effect(() => {
    const rtl = stackedTranslations.activeIds.some(
      (id) => TRANSLATION_CATALOGUE_BY_ID.get(id)?.direction === "rtl",
    );
    if (rtl) void loadArabicFont("noto-naskh-arabic");
  });
  onDestroy(() => stackedController.dispose());

  const READER_BAR_HEIGHT = 56;
  $effect(() =>
    registerTypographyWrapper(
      keepVisibleVerse(() => (stickyNav.collapsed ? 0 : stickyNav.height) + READER_BAR_HEIGHT),
    ),
  );

  onMount(() => {
    void loadQuranData()
      .then((qd) => {
        stackedQuranData = qd;
        reader.setPosition(positionForGlobal(qd, data.startGlobal));
      })
      .catch(() => {});
  });
  $effect(() => {
    const startGlobal = data.startGlobal;
    const quranData = peekQuranData();
    if (quranData) reader.setPosition(positionForGlobal(quranData, startGlobal));
  });
  function markVisibleRead(): void {
    const navBottom = (stickyNav.collapsed ? 0 : stickyNav.height) + READER_BAR_HEIGHT;
    const rows = document.querySelectorAll<HTMLElement>("[data-verse-anchor]");
    for (const row of rows) {
      if (row.getBoundingClientRect().bottom > navBottom + 1) {
        const [surah, ayah] = (row.dataset.verseAnchor ?? "").split(":");
        const num = Number(surah);
        const n = Number(ayah);
        if (Number.isSafeInteger(num) && num > 0 && Number.isSafeInteger(n) && n > 0) {
          reader.markRead(num, n, rangeSourceId ?? undefined);
        }
        return;
      }
    }
  }

  let lastMarkAt = 0;
  function onScroll(): void {
    const now = performance.now();
    if (now - lastMarkAt < 250) return;
    lastMarkAt = now;
    markVisibleRead();
  }
  let readStatus = $state<"ready" | "loading" | "offline" | "error">("loading");
  let displayed = $state.raw<RangeDisplaySnapshot>(
    untrack(() => ({
      ayahs: data.ayahs,
      normalizations: data.normalizations,
      surahs: data.surahs,
    })),
  );

  interface RenderedGroup {
    surah: SurahLink;
    ayahs: readonly Ayah[];
    normalization: SurahNormalization;
    opener: string | null;
  }

  const groups = $derived.by<RenderedGroup[]>(() => {
    const list = groupRangeAyahs(displayed.ayahs, displayed.normalizations);
    const byNum = new Map<number, SurahLink>();
    for (const surah of displayed.surahs) byNum.set(surah.num, surah);
    const out: RenderedGroup[] = [];
    for (const g of list) {
      const surah = byNum.get(g.surah);
      if (surah) {
        out.push({ surah, ayahs: g.ayahs, normalization: g.normalization, opener: g.opener });
      }
    }
    return out;
  });

  const ctx = $derived(routeContextFromParams(page.params));

  const rangeSourceId = $derived(
    ctx.kind === SourceKind.Arabic ? null : translationIdFromSegments(ctx.lang, ctx.translator),
  );
  const isArabic = $derived(rangeSourceId === null);
  const readSourceId = $derived(rangeSourceId ?? reader.arabicScript);
  const viewKey = $derived(`${readSourceId}:${data.kind}:${data.index}`);
  trackReaderView({ key: () => viewKey, sourceId: () => rangeSourceId });
  trackReaderThread({
    key: () => `${data.kind}:${data.index}`,
    target: () => {
      const first = parseVerseKey(data.first);
      if (first === null) return null;
      return {
        scope: `${data.kind}:${data.index}`,
        surah: first.surah,
        ayah: first.ayah,
        exact: false,
        sourceId: readSourceId,
      };
    },
    onResume: (thread) => {
      const global = peekQuranData()?.globalIndexOf(thread.surah, thread.ayah);
      if (global !== undefined && global >= data.startGlobal && global <= data.endGlobal) {
        void revealVerseMarker(thread.surah, thread.ayah);
        return;
      }
      void resumeThread(thread, ctx, { replaceState: true });
    },
  });

  function openSurah(surah: SurahLink): void {
    void goto(publicHref(readerHrefFor(copy.locale, surahPathFor(ctx, surah))));
  }

  const MAX = $derived(RANGE_MAX[data.kind]);
  function rangeHref(kind: RangePageData["kind"], index: number): `/${string}` {
    let quranHref: `/${string}`;
    switch (kind) {
      case "page":
        quranHref = globalPagePathFor(ctx, index);
        break;
      case "juz":
        quranHref = juzPathFor(ctx, index);
        break;
      case "hizb":
        quranHref = hizbPathFor(ctx, index);
        break;
    }
    return readerHrefFor(copy.locale, quranHref);
  }

  const prevHref = $derived(data.index > 1 ? rangeHref(data.kind, data.index - 1) : null);
  const nextHref = $derived(data.index < MAX ? rangeHref(data.kind, data.index + 1) : null);

  function uniqueSurahsForAyahs(
    ayahs: readonly Ayah[],
    allSurahs: readonly SurahLink[],
  ): SurahLink[] {
    const byNum = new Map<number, SurahLink>();
    for (const s of allSurahs) byNum.set(s.num, s);
    const surahs: SurahLink[] = [];
    const seen = new Set<number>();
    for (const a of ayahs) {
      if (seen.has(a.surah)) continue;
      seen.add(a.surah);
      const entry = byNum.get(a.surah);
      if (entry) {
        surahs.push({
          num: entry.num,
          slug: entry.slug,
          name: entry.name,
          arabic: entry.arabic,
          meaning: entry.meaning,
        });
      }
    }
    return surahs;
  }

  function statusForFailure(failure: { kind?: string } | undefined): "offline" | "error" {
    if (failure?.kind === "transport" || failure?.kind === "timeout" || failure?.kind === "worker") {
      return "offline";
    }
    return "error";
  }

  async function runClientRead(
    key: RangeRouteKey,
    serverData: RangePageData,
    sourceId: string | null,
  ): Promise<void> {
    readStatus = "loading";
    try {
      const quranData = await loadQuranData();
      if (!quranWorker.ready) await quranWorker.whenReady().catch(() => undefined);
      const range = await quranWorker.readRange(
        serverData.startGlobal,
        serverData.endGlobal,
        ayahIndexValidator(quranData),
        sourceId ?? undefined,
      );
      const snapshot: RangeDisplaySnapshot = {
        ayahs: range.ayahs,
        normalizations: range.normalizations,
        surahs: uniqueSurahsForAyahs(range.ayahs, quranData.surahs),
      };
      if (coord.applyClientResult(key, snapshot).applied) {
        displayed = coord.currentSnapshot();
        readStatus = "ready";
      }
    } catch (err) {
      const failure =
        err instanceof ReadChainError ? (err.workerFailure ?? err.apiFailure) : undefined;
      coord.markFailed(key, failure);
      displayed = coord.currentSnapshot();
      readStatus = statusForFailure(failure);
    }
  }

  $effect.pre(() => {
    const serverData = data;
    const sourceId = readSourceId;
    const key = rangeRouteKey(sourceId, serverData.kind, serverData.index);
    let serverSnapshot: RangeDisplaySnapshot = {
      ayahs: serverData.ayahs,
      normalizations: serverData.normalizations,
      surahs: serverData.surahs,
    };
    if (serverSnapshot.normalizations.some((normalization) => normalization.sourceId !== sourceId))
      serverSnapshot = { ayahs: [], normalizations: [], surahs: [] };
    const decision = coord.installServer(key, serverSnapshot);
    displayed = serverSnapshot;
    readStatus = serverSnapshot.ayahs.length > 0 ? "ready" : "loading";
    if (decision.read) void runClientRead(key, serverData, sourceId);
  });

  onMount(() => {
    const stop = quranWorker.onStatus((status) => {
      if (status !== "ready") return;
      const retryKey = coord.canRetry();
      if (!retryKey) return;
      void runClientRead(retryKey, data, retryKey.sourceId);
    });
    return stop;
  });
</script>

<svelte:window onscroll={onScroll} />

<div
  class="flex flex-col gap-4"
  data-source-kind={isArabic ? "arabic" : "translation"}
  aria-busy={readStatus === "loading"}
>
  <div class="sr-only" aria-live="polite">{stackedAnnouncement}</div>
  <ResumePill />
  <TooltipProvider delayDuration={300}>
    {#each groups as g, groupIndex (g.surah.num)}
      <section class={groupIndex > 0 ? "mt-12" : "pt-4"}>
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <button
                {...props}
                type="button"
                onclick={() => openSurah(g.surah)}
                aria-label={`${g.surah.num}. ${g.surah.name}`}
                class="group flex w-full cursor-pointer items-center gap-4 rounded-card border border-brand/20 bg-brand/10 p-4 text-start transition-colors hover:border-brand/40 hover:bg-brand/15 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring sm:gap-6 sm:p-6 dark:bg-brand/15 dark:hover:bg-brand/20"
              >
                <span
                  dir="rtl"
                  lang="ar"
                  class="shrink-0 text-headline text-brand-ink"
                  style="font-family: var(--font-arabic)"
                >
                  {g.surah.arabic}
                </span>
                <span class="flex min-w-0 flex-1 flex-col gap-1">
                  <span class="truncate text-lg font-medium text-brand-ink tabular-nums">
                    {g.surah.num}. {g.surah.name}
                  </span>
                  {#if g.surah.meaning}
                    <span class="truncate text-sm text-foreground-secondary">
                      {g.surah.meaning}
                    </span>
                  {/if}
                </span>
                <Icon
                  name="arrow-right"
                  size={16}
                  class="shrink-0 text-brand-ink transition-colors group-hover:text-foreground rtl:rotate-180"
                />
              </button>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent>{copy.range.fullSurah}</TooltipContent>
        </Tooltip>
        {#if g.opener}
          <div class="my-8 flex justify-center">
            <Bismillah class="w-44 text-quran-foreground sm:w-48" title={g.opener} />
          </div>
        {:else}
          <div class="mb-6" aria-hidden="true"></div>
        {/if}
        <ol class="ayah-list flex list-none flex-col p-0">
          {#each g.ayahs as a (a.key)}
            <VerseRow
              text={bodyText(a.text, a.ayah, g.normalization)}
              n={a.ayah}
              vKey={a.key}
              script={g.normalization.script}
              stacked={stackedFor(stackedController.state, a.key)}
              stackedPending={loadingFor(stackedController.state, a.key)}
              stackedErrored={erroredFor(stackedController.state, a.key)}
              stackedErrorLabel={copy.stacked.error}
            />
          {/each}
        </ol>
      </section>
    {/each}
  </TooltipProvider>

  {#if displayed.ayahs.length === 0}
    <div
      class="rounded-card border border-border px-6 py-12 text-center text-sm text-foreground-secondary"
      role={readStatus === "loading" ? "status" : "alert"}
      aria-live={readStatus === "loading" ? "polite" : "assertive"}
    >
      {#if readStatus === "loading"}
        {copy.sidebar.loadingNavigation}
      {:else if readStatus === "offline"}
        {copy.shell.networkUnavailable}
      {:else}
        {isArabic ? copy.shell.networkUnavailable : copy.range.translationUnavailable}
      {/if}
    </div>
  {/if}

  {#if prevHref || nextHref}
    <nav class="pt-8 pb-4">
      <div class="grid w-full grid-cols-1 gap-4 sm:grid-cols-2">
        {#if prevHref}
          <OutlineCard
            href={publicHref(prevHref)}
            data-sveltekit-preload-data="hover"
            aria-label={copy.range.item(data.kind, data.index - 1)}
            class="group flex-row items-center gap-3 p-4 text-start"
          >
            <Icon
              name="arrow-right"
              size={16}
              class="shrink-0 -scale-x-100 text-muted-foreground transition-colors group-hover:text-foreground"
            />
            <span class="truncate text-sm font-medium text-foreground">
              {copy.range.item(data.kind, data.index - 1)}
            </span>
          </OutlineCard>
        {:else}
          <span class="hidden sm:block" aria-hidden="true"></span>
        {/if}
        {#if nextHref}
          <OutlineCard
            href={publicHref(nextHref)}
            data-sveltekit-preload-data="hover"
            aria-label={copy.range.item(data.kind, data.index + 1)}
            class="group flex-row items-center justify-end gap-3 p-4 text-end"
          >
            <span class="truncate text-sm font-medium text-foreground">
              {copy.range.item(data.kind, data.index + 1)}
            </span>
            <Icon
              name="arrow-right"
              size={16}
              class="shrink-0 text-muted-foreground transition-colors group-hover:text-foreground"
            />
          </OutlineCard>
        {/if}
      </div>
    </nav>
  {/if}
</div>

<style>
  :global([data-reader-mode="reading"] [data-source-kind="arabic"]) .ayah-list {
    display: block;
    direction: rtl;
    text-align: justify;
    text-align-last: center;
  }

  :global([data-reader-mode="reading"] [data-source-kind="translation"]) .ayah-list {
    display: block;
    text-align: justify;
  }
</style>
