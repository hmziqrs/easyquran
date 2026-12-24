<script lang="ts">
  import { page } from "$app/state";
  import { BrowseMode, reader } from "#lib/stores/reader.svelte.js";
  import {
    globalPagePathFor,
    juzPathFor,
    routeContextFromParams,
    surahAyahPathFor,
    surahMeta,
    surahPathFor,
    parseKey,
    type SurahRouteContext,
  } from "#lib/data/quran.js";
  import { SurahSort, surahsInSortOrder } from "#lib/data/quran-browse.js";
  import { loadQuranData } from "#lib/data/quran-data-client.js";
  import { RangeKind, type QuranData } from "#lib/data/quran-data.js";
  import { hizbRange, juzOfPage } from "#lib/data/mushaf-divisions.js";
  import type { CatalogEntry, RangeEntry } from "#lib/data/quran-types.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { cn } from "#lib/utils.js";
  import type { Snippet } from "svelte";
  import {
    SidebarHeader,
    SidebarContent,
    SidebarGroup,
    SidebarGroupContent,
    SidebarMenuButton,
    useSidebar,
  } from "@hmziqrs/brand-svelte/ui/sidebar";
  import { Sheet, SheetContent, SheetTitle } from "@hmziqrs/brand-svelte/ui/sheet";
  import SidebarVirtualList from "./SidebarVirtualList.svelte";
  import TabStrip from "@hmziqrs/brand-svelte/components/tab-strip.svelte";
  import { ayahTabSurah } from "./ayah-tab";

  const BROWSE = [
    BrowseMode.Surah,
    BrowseMode.Ayah,
    BrowseMode.Juz,
    BrowseMode.Page,
    BrowseMode.Ruku,
    BrowseMode.Manzil,
    BrowseMode.Sajda,
  ] as const;
  const SORTS = [SurahSort.Mushaf, SurahSort.Revelation] as const;
  type BrowseRangeKind = "juz" | "page" | "ruku" | "manzil";
  const ROW =
    "h-auto items-center gap-3 px-3 py-2 data-[active=true]:bg-brand/10 data-[active=true]:text-brand-ink dark:data-[active=true]:bg-brand/20";
  const copy = getReaderUiCopy();
  const sidebar = useSidebar();
  const drawerOpen = $derived(sidebar.isMobile ? sidebar.openMobile : sidebar.open);
  const dataPromise = $derived(drawerOpen ? loadQuranData() : null);

  let contentEl: HTMLDivElement | null = $state(null);
  let surahSort = $state<SurahSort>(SurahSort.Mushaf);

  function setDrawerOpen(open: boolean): void {
    if (sidebar.isMobile) sidebar.setOpenMobile(open);
    else sidebar.setOpen(open);
  }

  function onItemClick() {
    setDrawerOpen(false);
  }

  const browseItems = BROWSE.map((mode) => ({ value: mode, label: copy.sidebar.mode(mode) }));
  const sortItems = SORTS.map((sort) => ({
    value: sort,
    label: sort === SurahSort.Revelation ? copy.sidebar.sortRevelation : copy.sidebar.sortMushaf,
  }));

  function onBrowseChange(value: string) {
    const mode = BROWSE.find((b) => b === value);
    if (mode !== undefined) selectBrowse(mode);
  }

  function onSortChange(value: string) {
    const sort = SORTS.find((s) => s === value);
    if (sort !== undefined) surahSort = sort;
  }

  function selectBrowse(browse: BrowseMode) {
    reader.setBrowse(browse);
    if (browse !== BrowseMode.Ayah) return;
    void loadQuranData().then((quranData) => {
      const current = ayahTabSurah(quranData, page.params, reader.current);
      void reader.refreshFromWorker(current.num);
    });
  }

  const routeCtx = $derived<SurahRouteContext>(routeContextFromParams(page.params));

  function surahHref(slug: string): `/${string}` {
    return readerHrefFor(copy.locale, surahPathFor(routeCtx, slug));
  }

  function rangeKindFor(browse: BrowseMode): BrowseRangeKind {
    if (browse === BrowseMode.Juz) return "juz";
    if (browse === BrowseMode.Ruku) return "ruku";
    if (browse === BrowseMode.Manzil) return "manzil";
    return "page";
  }

  function verseTarget(
    quranData: QuranData,
    key: string,
  ): { surah: CatalogEntry; ayah: number } | null {
    const { num, n } = parseKey(key);
    const surah = quranData.surahByNum(num);
    return surah ? { surah, ayah: n } : null;
  }

  function verseHref(target: { surah: CatalogEntry; ayah: number }): string {
    return publicHref(
      readerHrefFor(copy.locale, surahAyahPathFor(routeCtx, target.surah, target.ayah)),
    );
  }

  function rangeHref(kind: BrowseRangeKind, rg: RangeEntry, quranData: QuranData): string | null {
    if (kind === "ruku" || kind === "manzil") {
      const target = verseTarget(quranData, rg.first);
      return target ? verseHref(target) : null;
    }
    const quranHref =
      kind === "juz" ? juzPathFor(routeCtx, rg.index) : globalPagePathFor(routeCtx, rg.index);
    return publicHref(readerHrefFor(copy.locale, quranHref));
  }

  const isJuzRoute = $derived((page.route.id ?? "").includes("/juz/"));
  const isHizbRoute = $derived((page.route.id ?? "").includes("/hizb/"));

  function toIndex(v: string | undefined): number | null {
    const n = v ? Number(v) : Number.NaN;
    return Number.isSafeInteger(n) && n > 0 ? n : null;
  }

  function clampAyah(surah: CatalogEntry, n: number): number {
    return Number.isSafeInteger(n) && n >= 1 && n <= surah.ayahCount ? n : 1;
  }

  function routeAyah(quranData: QuranData, surah: CatalogEntry): number {
    const hash = new RegExp(`^#ayah-${surah.num}-(\\d+)$`).exec(page.url.hash)?.[1];
    if (hash !== undefined) return clampAyah(surah, Number(hash));
    const shared = /^(\d+):(\d+)$/.exec(page.url.searchParams.get("v") ?? "");
    if (shared && Number(shared[1]) === surah.num) return clampAyah(surah, Number(shared[2]));
    const position = reader.position;
    if (position) {
      const start = quranData.rangeByIndex(RangeKind.Page, position.globalPage)?.startGlobal;
      const surahEnd = surah.startGlobal + surah.ayahCount - 1;
      if (start !== undefined && start >= surah.startGlobal && start <= surahEnd) {
        return start - surah.startGlobal + 1;
      }
    }
    return 1;
  }

  function currentGlobal(quranData: QuranData): number | null {
    const slug = page.params.surah;
    if (slug) {
      const s = quranData.surahBySlug(slug);
      if (!s) return null;
      return quranData.globalIndexOf(s.num, routeAyah(quranData, s)) ?? s.startGlobal;
    }
    const n = toIndex(page.params.n);
    if (n === null) return null;
    if (isHizbRoute) return hizbRange(quranData, n)?.startGlobal ?? null;
    const kind = isJuzRoute ? RangeKind.Juz : RangeKind.Page;
    return quranData.rangeByIndex(kind, n)?.startGlobal ?? null;
  }

  const juzPageCounts = new WeakMap<QuranData, Map<number, number>>();
  function pagesInJuz(quranData: QuranData, juz: RangeEntry): number {
    let counts = juzPageCounts.get(quranData);
    if (!counts) {
      counts = new Map();
      const pageRanges = quranData.ranges(RangeKind.Page);
      for (const j of quranData.ranges(RangeKind.Juz)) {
        counts.set(
          j.index,
          pageRanges.filter((p) => p.startGlobal >= j.startGlobal && p.startGlobal <= j.endGlobal).length,
        );
      }
      juzPageCounts.set(quranData, counts);
    }
    return counts.get(juz.index) ?? 0;
  }

  function surahNameOf(quranData: QuranData, num: number): string {
    return quranData.surahByNum(num)?.name ?? `${copy.sidebar.mode("surah")} ${num}`;
  }

  function rangeEnd(quranData: QuranData, rg: RangeEntry): string {
    const start = parseKey(rg.first);
    const end = parseKey(rg.last);
    if (start.num === end.num) return `→ ${rg.last}`;
    return `→ ${surahNameOf(quranData, end.num)} ${rg.last}`;
  }

  function rangeDetail(quranData: QuranData, kind: BrowseRangeKind, rg: RangeEntry): string {
    const end = rangeEnd(quranData, rg);
    if (kind === "juz") return `${end} · ${copy.index.pageCount(pagesInJuz(quranData, rg))}`;
    if (kind === "manzil") return end;
    return `${end} · ${copy.sidebar.rangeItem("juz", juzOfPage(quranData, rg.startGlobal))}`;
  }

  function rangeRow(ranges: readonly RangeEntry[], global: number | null): number {
    if (global === null) return -1;
    return ranges.findIndex((r) => global >= r.startGlobal && global <= r.endGlobal);
  }
</script>


{#snippet indexBadge(value: number, active: boolean, srLabel?: string)}
  <span
    class={[
      "flex h-8 min-w-8 flex-none items-center justify-center rounded-control border px-1 text-xs font-medium tabular-nums",
      active
        ? "border-transparent bg-brand/10 text-brand-ink dark:bg-brand/20"
        : "border-border text-muted-foreground",
    ]}
  >
    {#if srLabel}
      <span class="sr-only">{srLabel}</span>
      <span aria-hidden="true">{value}</span>
    {:else}
      {value}
    {/if}
  </span>
{/snippet}

{#snippet navRow(
  href: string,
  isActive: boolean | undefined,
  ariaCurrent: "page" | undefined,
  cls: string,
  body: Snippet,
  entry: boolean = true,
)}
  <div data-sidebar="menu-item" class="group/menu-item relative">
    <SidebarMenuButton isActive={isActive} aria-current={ariaCurrent} class={cn(cls, "bg-transparent")}>
      {#snippet child({ props })}
        <a
          {...props}
          {href}
          data-session-origin={entry ? "index" : undefined}
          data-sveltekit-preload-data="hover"
          onclick={onItemClick}
        >
          {@render body()}
        </a>
      {/snippet}
    </SidebarMenuButton>
  </div>
{/snippet}

<Sheet bind:open={() => drawerOpen, setDrawerOpen}>
<SheetContent
  side="left"
  data-sidebar="sidebar"
  showCloseButton={false}
  class="gap-0 bg-sidebar p-0 text-sidebar-foreground"
>
  <SheetTitle class="sr-only">{copy.sidebar.browseLabel}</SheetTitle>
  <SidebarHeader class="gap-2">
    <TabStrip
      variant="segmented"
      driver="pressed"
      label={copy.sidebar.browseLabel}
      items={browseItems}
      value={reader.browseMode}
      onvaluechange={onBrowseChange}
      class="w-full capitalize [scrollbar-width:none] *:shrink-0 *:text-xs [&::-webkit-scrollbar]:hidden"
    />
    {#if reader.browseSurah}
      <div class="flex items-center gap-2">
        <span id="surah-sort-label" class="flex-none text-xs text-muted-foreground">
          {copy.sidebar.sortLabel}
        </span>
        <TabStrip
          variant="segmented"
          driver="pressed"
          label={copy.sidebar.sortLabel}
          items={sortItems}
          value={surahSort}
          onvaluechange={onSortChange}
          class="grid w-auto flex-1 grid-cols-2 *:px-2 *:text-xs"
        />
      </div>
    {/if}
  </SidebarHeader>

  <SidebarContent bind:ref={contentEl}>
    {#if dataPromise}
      {#await dataPromise}
        <p class="px-4 py-3 text-sm text-muted-foreground" aria-live="polite">
          {copy.sidebar.loadingNavigation}
        </p>
      {:then quranData}
        {const current = $derived(ayahTabSurah(quranData, page.params, reader.current))}
        {#if reader.browseSurah}
          {const surahs = $derived(surahsInSortOrder(quranData.surahs, surahSort))}
          <SidebarGroup>
            <SidebarGroupContent>
              <SidebarVirtualList
                getScrollElement={() => contentEl}
                count={surahs.length}
                estimateSize={56}
                activeIndex={surahs.findIndex((s) => s.slug === page.params.surah)}
              >
                {#snippet item(i)}
                  {const s = $derived(surahs[i]!)}
                  {const active = $derived(page.params.surah === s.slug)}
                  {#snippet body()}
                    {@render indexBadge(s.num, active)}
                    <span class="flex min-w-0 flex-1 flex-col gap-1">
                      <span class="truncate text-sm font-medium text-foreground">{s.name}</span>
                      <span class="truncate text-xs text-foreground-secondary">
                        {s.meaning} · {surahMeta(s)}
                      </span>
                    </span>
                    <span dir="rtl" lang="ar" class="flex-none font-quran text-lg leading-none text-foreground">
                      {s.arabic}
                    </span>
                  {/snippet}
                  {@render navRow(
                    publicHref(surahHref(s.slug)),
                    active,
                    active ? "page" : undefined,
                    ROW,
                    body,
                  )}
                {/snippet}
              </SidebarVirtualList>
            </SidebarGroupContent>
          </SidebarGroup>
        {:else if reader.browseAyah}
          {const cur = $derived(current)}
          {const verses = $derived(reader.versesFor(cur.num))}
          {const routeVerse = $derived(routeAyah(quranData, cur))}
          {#key verses.length}
          <SidebarGroup>
            <SidebarGroupContent>
              <SidebarVirtualList
                getScrollElement={() => contentEl}
                count={verses.length}
                estimateSize={44}
                activeIndex={routeVerse - 1}
              >
                {#snippet item(i)}
                  {const n = $derived(i + 1)}
                  {const v = $derived(verses[i])}
                  {#if v}
                    {const active = $derived(n === routeVerse)}
                    {#snippet body()}
                      {@render indexBadge(n, active)}
                      <span dir="rtl" class="min-w-0 flex-1 truncate font-arabic text-base">
                        {v}
                      </span>
                    {/snippet}
                    {@render navRow(
                      publicHref(
                        readerHrefFor(copy.locale, surahAyahPathFor(routeCtx, cur, n)),
                      ),
                      active ? true : undefined,
                      active ? "page" : undefined,
                      ROW,
                      body,
                      false,
                    )}
                  {/if}
                {/snippet}
              </SidebarVirtualList>
            </SidebarGroupContent>
          </SidebarGroup>
          {/key}
        {:else if reader.browseMode === BrowseMode.Sajda}
          {const sajdas = $derived(quranData.sajdas())}
          {const cur = $derived(currentGlobal(quranData))}
          <SidebarGroup>
            <SidebarGroupContent>
              <SidebarVirtualList
                getScrollElement={() => contentEl}
                count={sajdas.length}
                estimateSize={44}
                activeIndex={sajdas.findIndex((s) => s.globalIndex === cur)}
              >
                {#snippet item(i)}
                  {const sajda = $derived(sajdas[i]!)}
                  {const target = $derived(verseTarget(quranData, `${sajda.surah}:${sajda.ayah}`))}
                  {#if target}
                    {const active = $derived(sajda.globalIndex === cur)}
                    {#snippet body()}
                      {@render indexBadge(i + 1, active, `${copy.index.sajda} ${i + 1}`)}
                      <span class="flex min-w-0 flex-1 flex-col gap-1">
                        <span class="truncate text-sm font-medium text-foreground">
                          {target.surah.name} {sajda.surah}:{sajda.ayah}
                        </span>
                        <span class="truncate text-xs text-foreground-secondary">
                          {copy.index.sajda} · {copy.sidebar.sajdaKind(sajda.kind)}
                        </span>
                      </span>
                    {/snippet}
                    {@render navRow(verseHref(target), active, active ? "page" : undefined, ROW, body)}
                  {/if}
                {/snippet}
              </SidebarVirtualList>
            </SidebarGroupContent>
          </SidebarGroup>
        {:else}
          {const rangeKind = $derived(rangeKindFor(reader.browseMode))}
          {const ranges = $derived(quranData.ranges(rangeKind))}
          {const activeRange = $derived(rangeRow(ranges, currentGlobal(quranData)))}
          {#key rangeKind}
          <SidebarGroup>
            <SidebarGroupContent>
              <SidebarVirtualList
                getScrollElement={() => contentEl}
                count={ranges.length}
                estimateSize={44}
                activeIndex={activeRange}
              >
                {#snippet item(i)}
                  {const rg = $derived(ranges[i]!)}
                  {const { num } = $derived(parseKey(rg.first))}
                  {const href = $derived(rangeHref(rangeKind, rg, quranData))}
                  {const active = $derived(i === activeRange)}
                  {#if href}
                    {#snippet body()}
                      {@render indexBadge(rg.index, active, copy.sidebar.rangeItem(rangeKind, rg.index))}
                      <span class="flex min-w-0 flex-1 flex-col gap-1">
                        <span class="truncate text-sm font-medium text-foreground">
                          {surahNameOf(quranData, num)} {rg.first}
                        </span>
                        <span class="truncate text-xs text-foreground-secondary">
                          {rangeDetail(quranData, rangeKind, rg)}
                        </span>
                      </span>
                    {/snippet}
                    {@render navRow(href, active, active ? "page" : undefined, ROW, body)}
                  {/if}
                {/snippet}
              </SidebarVirtualList>
            </SidebarGroupContent>
          </SidebarGroup>
          {/key}
        {/if}
      {:catch}
        <p class="px-4 py-3 text-sm text-muted-foreground" role="alert">{copy.sidebar.navigationError}</p>
      {/await}
    {/if}
  </SidebarContent>
</SheetContent>
</Sheet>
