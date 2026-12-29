<script lang="ts">
  import { onMount } from "svelte";
  import { toast } from "svelte-sonner";
  import IconTile from "@hmziqrs/brand-svelte/components/icon-tile.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import PageIntro from "@hmziqrs/brand-svelte/blocks/site/page-intro.svelte";
  import TabStrip from "@hmziqrs/brand-svelte/components/tab-strip.svelte";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import { Input } from "@hmziqrs/brand-svelte/ui/input";
  import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { Icon, Seo } from "#lib/components/index.js";
  import type { IconName } from "#lib/components/icon/icons.js";
  import { resumeCtxFor, snippetPathFor } from "#lib/data/quran.js";
  import { SUNNAH_AZKAR } from "#lib/data/adhkar-sunnah.js";
  import {
    SNIPPETS,
    SNIPPET_INDEX_DESCRIPTION,
    SNIPPET_INDEX_TITLE,
    SNIPPET_KIND_LABELS,
    SNIPPET_TIMING_LABELS,
    type Snippet,
    type SnippetKind,
    type SnippetRef,
    type SnippetText,
    type SnippetTiming,
  } from "#lib/data/snippets.js";
  import { homeCards, newCardId, nowStamp, type SnippetCard } from "#lib/home/cards.svelte.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { localizeHref } from "#lib/paraglide/runtime.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import ReaderShell from "#src/routes/(application)/_reader/ReaderShell.svelte";
  import SunnahAzkarSection from "./SunnahAzkarSection.svelte";

  let { data } = $props();

  const copy = getReaderUiCopy();
  const ctx = $derived(resumeCtxFor(reader.lastRead, { kind: "arabic" }));

  type AzkarSourceTab = "quran" | "sunnah";
  type TimingFilter = "all" | SnippetTiming;

  const TIMING_FILTERS: readonly TimingFilter[] = [
    "all",
    "morning-evening",
    "after-prayer",
    "before-sleep",
    "upon-waking",
    "friday",
    "distress",
    "travel",
    "anytime",
  ];

  const ARABIC_DIACRITICS = /[\u064B-\u065F\u0670]/gu;

  let activeTab = $state<AzkarSourceTab>("quran");
  let activeTiming = $state<TimingFilter>("all");
  let searchQuery = $state("");
  let combosOnly = $state(false);

  onMount(() => {
    homeCards.hydrate();
  });

  const KIND_ICON = {
    essential: "book",
    azkar: "sun",
    dua: "moon",
  } satisfies Record<SnippetKind, IconName>;

  function localized(text: SnippetText): string {
    if (copy.locale === "ar") return text.ar;
    return text.en;
  }

  function normalizeSearch(value: string): string {
    return value.replace(ARABIC_DIACRITICS, "").toLowerCase().trim();
  }

  function effectiveSourceId(): string | null {
    return stackedTranslations.enabled ? (stackedTranslations.ids[0] ?? null) : null;
  }

  function findSnippetCard(slug: string): SnippetCard | undefined {
    return homeCards.list.find((card): card is SnippetCard => card.kind === "snippet" && card.slug === slug);
  }

  function toggleSnippetCard(event: MouseEvent, snippet: Snippet): void {
    event.preventDefault();
    event.stopPropagation();
    const existing = findSnippetCard(snippet.slug);
    if (existing !== undefined) {
      homeCards.remove(existing.id);
      toast.success(
        copy.locale === "ar"
          ? `أُزيل «${snippet.title.ar}» من الرئيسية`
          : `Removed "${snippet.title.en}" from Home`,
      );
      return;
    }
    const added = homeCards.add({
      id: newCardId(),
      kind: "snippet",
      slug: snippet.slug,
      sourceId: effectiveSourceId(),
      count: 0,
      target: snippet.count,
      createdAt: nowStamp(),
    });
    if (!added) {
      toast.error(
        copy.locale === "ar"
          ? "اكتملت بطاقات الرئيسية (٢٤ بطاقة)"
          : "Home card limit reached (24 cards)",
      );
      return;
    }
    toast.success(
      copy.locale === "ar"
        ? `أُضيف «${snippet.title.ar}» إلى الرئيسية`
        : `Added "${snippet.title.en}" to Home`,
    );
  }

  function bookmarkTooltip(pinned: boolean): string {
    if (pinned) return copy.locale === "ar" ? "إزالة من الرئيسية" : "Remove from Home";
    return copy.locale === "ar" ? "إضافة إلى الرئيسية" : "Add to Home";
  }

  function bookmarkButtonClass(pinned: boolean): string {
    if (pinned) {
      return "size-9 rounded-control border-brand/40 bg-brand/10 text-brand-ink hover:bg-brand/15 dark:bg-brand/20";
    }
    return "size-9 rounded-control bg-background/80 text-muted-foreground hover:text-foreground";
  }

  function timingPillClass(active: boolean): string {
    if (active) {
      return "inline-flex h-9 cursor-pointer items-center rounded-control border border-brand/40 bg-brand/10 px-3 text-xs font-medium text-brand-ink transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring dark:bg-brand/20";
    }
    return "inline-flex h-9 cursor-pointer items-center rounded-control border border-border bg-transparent px-3 text-xs font-medium text-muted-foreground transition-colors hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
  }

  function detailHref(slug: string): string {
    const localizedSlugPath = localizeHref(snippetPathFor(ctx, slug));
    return publicHref(`/${localizedSlugPath.slice(1)}`);
  }

  function refsLabel(refs: readonly SnippetRef[]): string {
    const first = refs.slice(0, 3).map((ref) =>
      ref.ayahStart === ref.ayahEnd
        ? `${ref.surah}:${ref.ayahStart}`
        : `${ref.surah}:${ref.ayahStart}-${ref.ayahEnd}`,
    );
    if (refs.length > 3) return `${first.join(" · ")} +${refs.length - 3}`;
    return first.join(" · ");
  }

  function timingFilterLabel(filter: TimingFilter): string {
    if (filter === "all") return copy.locale === "ar" ? "الكل" : "All";
    return localized(SNIPPET_TIMING_LABELS[filter]);
  }

  function snippetMatchesTiming(snippet: Snippet, filter: TimingFilter): boolean {
    if (filter === "all") return true;
    const timings = snippet.timing ?? [];
    if (filter === "morning-evening") {
      return timings.includes("morning-evening") || timings.includes("morning") || timings.includes("evening");
    }
    return timings.includes(filter);
  }

  function snippetMatchesQuery(snippet: Snippet, query: string): boolean {
    if (query.length === 0) return true;
    const fields: string[] = [
      snippet.slug,
      snippet.title.en,
      snippet.title.ar,
      snippet.description.en,
      snippet.description.ar,
    ];
    if (snippet.source) {
      fields.push(snippet.source.en, snippet.source.ar);
    }
    if (snippet.countNote) {
      fields.push(snippet.countNote.en, snippet.countNote.ar);
    }
    for (const ref of snippet.refs) {
      fields.push(`${ref.surah}:${ref.ayahStart}`);
      fields.push(`${ref.surah}:${ref.ayahEnd}`);
      fields.push(`${ref.surah}:${ref.ayahStart}-${ref.ayahEnd}`);
    }
    return fields.some((field) => normalizeSearch(field).includes(query));
  }

  function clearFilters(): void {
    activeTiming = "all";
    searchQuery = "";
    combosOnly = false;
  }

  const normalizedQuery = $derived(normalizeSearch(searchQuery));
  const hasActiveFilters = $derived(
    activeTiming !== "all" || normalizedQuery.length > 0 || combosOnly,
  );

  const filteredGroups = $derived(
    data.groups
      .map((group) => ({
        kind: group.kind,
        snippets: group.snippets.filter((snippet) => {
          if (!snippetMatchesTiming(snippet, activeTiming)) return false;
          if (combosOnly && !snippet.isCombo) return false;
          return snippetMatchesQuery(snippet, normalizedQuery);
        }),
      }))
      .filter((group) => group.snippets.length > 0),
  );

  const filteredCount = $derived(
    filteredGroups.reduce((sum, group) => sum + group.snippets.length, 0),
  );

  const tabItems = $derived([
    {
      value: "quran",
      label: copy.locale === "ar" ? `من القرآن (${SNIPPETS.length})` : `In the Qur'an (${SNIPPETS.length})`,
    },
    {
      value: "sunnah",
      label: copy.locale === "ar" ? `أذكار مأثورة (${SUNNAH_AZKAR.length})` : `Prophetic azkar (${SUNNAH_AZKAR.length})`,
    },
  ]);

  const title = $derived(localized(SNIPPET_INDEX_TITLE));
  const description = $derived(localized(SNIPPET_INDEX_DESCRIPTION));
</script>

<Seo path="/azkar" {title} {description} includeTextVariants={false} />

<ReaderShell textTools={false}>
  {#snippet header()}
    <span class="truncate text-sm font-medium text-muted-foreground">{title}</span>
  {/snippet}

  <TooltipProvider delayDuration={300}>
    <div class="flex flex-col gap-8 py-6">
      <div class="flex flex-col gap-4">
        <PageIntro {title} size="headline" />
        <p class="max-w-[46rem] text-base text-muted-foreground">{description}</p>
        <div class="flex flex-wrap items-center gap-3 pt-1">
          <TabStrip
            driver="panel"
            variant="segmented"
            label={copy.locale === "ar" ? "مصدر الأذكار" : "Azkar collection"}
            items={tabItems}
            value={activeTab}
            onValueChange={(next) => {
              if (next === "quran" || next === "sunnah") activeTab = next;
            }}
          />
        </div>
      </div>

      {#if activeTab === "quran"}
        <div class="flex flex-col gap-4">
          <div class="flex flex-wrap items-center gap-2">
            <div class="relative min-w-60 flex-1">
              <Icon
                name="search"
                size={16}
                class="pointer-events-none absolute start-3 top-1/2 -translate-y-1/2 text-muted-foreground"
              />
              <Input
                type="search"
                bind:value={searchQuery}
                placeholder={copy.locale === "ar"
                  ? "ابحث بالعنوان أو المصدر أو ٢:٢٥٥..."
                  : "Search title, source, or 2:255..."}
                aria-label={copy.locale === "ar" ? "بحث في الأذكار القرآنية" : "Search Qur'anic azkar"}
                class="h-9 rounded-control ps-8 pe-8"
              />
              {#if searchQuery.length > 0}
                <Tooltip>
                  <TooltipTrigger>
                    {#snippet child({ props })}
                      <Button
                        {...props}
                        type="button"
                        variant="ghost"
                        size="icon"
                        class="absolute end-0 top-0 size-9 rounded-control text-muted-foreground hover:text-foreground"
                        aria-label={copy.locale === "ar" ? "مسح البحث" : "Clear search"}
                        onclick={() => (searchQuery = "")}
                      >
                        <Icon name="x" size={14} />
                      </Button>
                    {/snippet}
                  </TooltipTrigger>
                  <TooltipContent>{copy.locale === "ar" ? "مسح البحث" : "Clear search"}</TooltipContent>
                </Tooltip>
              {/if}
            </div>

            <button
              type="button"
              aria-pressed={combosOnly}
              onclick={() => (combosOnly = !combosOnly)}
              class={timingPillClass(combosOnly)}
            >
              {copy.locale === "ar" ? "مجموعات فقط" : "Combos only"}
            </button>

            <span class="text-xs text-muted-foreground tabular-nums">
              {copy.locale === "ar"
                ? `${filteredCount} من ${SNIPPETS.length}`
                : `${filteredCount} of ${SNIPPETS.length}`}
            </span>

            {#if hasActiveFilters}
              <Button
                type="button"
                variant="outline"
                size="sm"
                class="h-9 rounded-control px-3 text-xs"
                onclick={clearFilters}
              >
                {copy.locale === "ar" ? "مسح التصفية" : "Clear filters"}
              </Button>
            {/if}
          </div>

          <nav
            aria-label={copy.locale === "ar" ? "تصفية حسب الوقت" : "Filter by time"}
            class="flex flex-wrap items-center gap-2"
          >
            {#each TIMING_FILTERS as filter (filter)}
              <button
                type="button"
                aria-pressed={activeTiming === filter}
                onclick={() => (activeTiming = filter)}
                class={timingPillClass(activeTiming === filter)}
              >
                {timingFilterLabel(filter)}
              </button>
            {/each}
          </nav>
        </div>

        {#if filteredGroups.length === 0}
          <div class="flex flex-col items-center justify-center gap-4 rounded-card border border-border bg-transparent p-12 text-center">
            <p class="text-sm text-muted-foreground">
              {copy.locale === "ar"
                ? "لا توجد أذكار مطابقة للتصفية الحالية."
                : "No Qur'anic azkar match the current filters."}
            </p>
            <Button
              type="button"
              variant="outline"
              class="h-9 rounded-control px-4 text-sm"
              onclick={clearFilters}
            >
              {copy.locale === "ar" ? "مسح التصفية" : "Clear filters"}
            </Button>
          </div>
        {:else}
          <div class="flex flex-col gap-12">
            {#each filteredGroups as group (group.kind)}
              <section class="flex flex-col gap-4" aria-labelledby="azkar-kind-{group.kind}">
                <div class="flex items-baseline justify-between gap-4 border-b border-reader-divider pb-3">
                  <h2
                    id="azkar-kind-{group.kind}"
                    class="text-sm font-medium text-muted-foreground"
                  >
                    {localized(SNIPPET_KIND_LABELS[group.kind])}
                  </h2>
                  <span class="text-xs text-muted-foreground tabular-nums">
                    {group.snippets.length}
                  </span>
                </div>

                <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
                  {#each group.snippets as snippet (snippet.slug)}
                    {const pinned = $derived(findSnippetCard(snippet.slug) !== undefined)}
                    <li class="relative">
                      <OutlineCard
                        href={detailHref(snippet.slug)}
                        data-session-origin="snippet"
                        data-sveltekit-preload-data="hover"
                        class="group h-full justify-between gap-4"
                      >
                        <div class="flex items-center justify-between gap-3 pe-12">
                          <IconTile tone="brand">
                            <Icon name={KIND_ICON[group.kind]} size={18} />
                          </IconTile>
                          <div class="flex items-center gap-2">
                            {#if snippet.isCombo}
                              <Tag tone="brand">{copy.locale === "ar" ? "مجموعة" : "Combo"}</Tag>
                            {/if}
                            {#if snippet.count && snippet.count > 1}
                              <Tag class="border border-border bg-transparent text-muted-foreground tabular-nums">
                                {snippet.count}×
                              </Tag>
                            {/if}
                          </div>
                        </div>

                        <div class="flex flex-col gap-2">
                          {#if copy.locale !== "ar"}
                            <span
                              lang="ar"
                              dir="rtl"
                              class="text-start text-xl text-foreground-secondary transition-colors group-hover:text-brand-ink"
                              style="font-family: var(--font-arabic); line-height: 2"
                            >
                              {snippet.title.ar}
                            </span>
                          {/if}
                          <h3 class="text-lg font-medium text-foreground">
                            {localized(snippet.title)}
                          </h3>
                          <p class="text-sm text-muted-foreground">
                            {localized(snippet.description)}
                          </p>
                        </div>

                        <div class="flex flex-col gap-3">
                          {#if snippet.timing && snippet.timing.length > 0}
                            <div class="flex flex-wrap items-center gap-2">
                              {#each snippet.timing.slice(0, 2) as slot (slot)}
                                <Tag class="border border-border bg-transparent text-muted-foreground">
                                  {localized(SNIPPET_TIMING_LABELS[slot])}
                                </Tag>
                              {/each}
                            </div>
                          {/if}

                          <div
                            class="flex items-center justify-between gap-2 text-xs text-muted-foreground tabular-nums"
                          >
                            <span class="truncate">{refsLabel(snippet.refs)}</span>
                            <Icon
                              name="arrow-right"
                              size={14}
                              class="shrink-0 transition-colors group-hover:text-foreground rtl:rotate-180"
                            />
                          </div>
                        </div>
                      </OutlineCard>

                      <div class="absolute top-4 end-4 z-10">
                        <Tooltip>
                          <TooltipTrigger>
                            {#snippet child({ props })}
                              <Button
                                {...props}
                                type="button"
                                variant="outline"
                                size="icon"
                                aria-pressed={pinned}
                                aria-label={bookmarkTooltip(pinned)}
                                class={bookmarkButtonClass(pinned)}
                                onclick={(event) => toggleSnippetCard(event, snippet)}
                              >
                                <Icon name={pinned ? "bookmark-fill" : "bookmark"} size={14} />
                              </Button>
                            {/snippet}
                          </TooltipTrigger>
                          <TooltipContent>{bookmarkTooltip(pinned)}</TooltipContent>
                        </Tooltip>
                      </div>
                    </li>
                  {/each}
                </ul>
              </section>
            {/each}
          </div>
        {/if}
      {:else}
        <SunnahAzkarSection locale={copy.locale} />
      {/if}
    </div>
  </TooltipProvider>
</ReaderShell>
