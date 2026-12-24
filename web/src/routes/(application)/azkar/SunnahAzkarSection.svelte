<script lang="ts">
  import { onMount } from "svelte";
  import { toast } from "svelte-sonner";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import { Input } from "@hmziqrs/brand-svelte/ui/input";
  import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@hmziqrs/brand-svelte/ui/tooltip";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import { SUNNAH_COUNT_MAX, sunnahCounts } from "#lib/azkar/sunnah-counts.svelte.js";
  import { Icon } from "#lib/components/icon/index.js";
  import {
    SUNNAH_AZKAR,
    SUNNAH_CATEGORY_LABELS,
    SUNNAH_CATEGORY_ORDER,
    type SunnahZikr,
    type SunnahZikrCategory,
  } from "#lib/data/adhkar-sunnah.js";
  import { SNIPPET_TIMING_LABELS, type SnippetText, type SnippetTiming } from "#lib/data/snippets.js";
  import { homeCards, newCardId, nowStamp, type ZikrCard } from "#lib/home/cards.svelte.js";
  import type { UiLocale } from "#lib/i18n/locales.js";

  let { locale }: { locale: UiLocale } = $props();

  type TimingFilter = "all" | SnippetTiming;
  type CategoryFilter = "all" | SunnahZikrCategory;

  const FILTER_OPTIONS: readonly TimingFilter[] = [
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

  const CATEGORY_OPTIONS: readonly CategoryFilter[] = ["all", ...SUNNAH_CATEGORY_ORDER];
  const ARABIC_DIACRITICS = /[\u064B-\u065F\u0670]/gu;
  const ZIKR_TEXT_MAX = 120;

  let activeFilter = $state<TimingFilter>("all");
  let activeCategory = $state<CategoryFilter>("all");
  let searchQuery = $state("");
  let combosOnly = $state(false);
  let copiedId = $state<string | null>(null);

  onMount(() => {
    homeCards.hydrate();
    return sunnahCounts.watch();
  });

  function localized(text: SnippetText): string {
    if (locale === "ar") return text.ar;
    return text.en;
  }

  function normalizeSearch(value: string): string {
    return value.replace(ARABIC_DIACRITICS, "").toLowerCase().trim();
  }

  function zikrCardText(arabic: string): string {
    const trimmed = arabic.trim();
    if (trimmed.length <= ZIKR_TEXT_MAX) return trimmed;
    const sliced = trimmed.slice(0, ZIKR_TEXT_MAX);
    const lastSpace = sliced.lastIndexOf(" ");
    if (lastSpace > 0) return sliced.slice(0, lastSpace);
    return sliced;
  }

  function isCardFor(card: ZikrCard, item: SunnahZikr): boolean {
    if (card.zikrId !== undefined) return card.zikrId === item.id;
    if (card.text !== zikrCardText(item.arabic)) return false;
    return SUNNAH_AZKAR.find((entry) => zikrCardText(entry.arabic) === card.text)?.id === item.id;
  }

  function findZikrCard(item: SunnahZikr): ZikrCard | undefined {
    return homeCards.list.find((card): card is ZikrCard => card.kind === "zikr" && isCardFor(card, item));
  }

  function toggleZikrCard(item: SunnahZikr): void {
    const existing = findZikrCard(item);
    if (existing !== undefined) {
      homeCards.remove(existing.id);
      toast.success(
        locale === "ar"
          ? `أُزيل «${item.title.ar}» من الرئيسية`
          : `Removed "${item.title.en}" from Home`,
      );
      return;
    }
    const target = item.count > 1 ? item.count : undefined;
    const added = homeCards.add({
      id: newCardId(),
      kind: "zikr",
      text: zikrCardText(item.arabic),
      zikrId: item.id,
      count: 0,
      target,
      createdAt: nowStamp(),
    });
    if (!added) {
      toast.error(
        locale === "ar"
          ? "اكتملت بطاقات الرئيسية (٢٤ بطاقة)"
          : "Home card limit reached (24 cards)",
      );
      return;
    }
    toast.success(
      locale === "ar"
        ? `أُضيف «${item.title.ar}» إلى الرئيسية`
        : `Added "${item.title.en}" to Home`,
    );
  }

  function bookmarkTooltip(pinned: boolean): string {
    if (pinned) return locale === "ar" ? "إزالة من الرئيسية" : "Remove from Home";
    return locale === "ar" ? "إضافة إلى الرئيسية" : "Add to Home";
  }

  function bookmarkButtonClass(pinned: boolean): string {
    if (pinned) {
      return "size-9 rounded-control border-brand/40 bg-brand/10 text-brand-ink hover:bg-brand/15 dark:bg-brand/20";
    }
    return "size-9 rounded-control";
  }

  function pillClass(active: boolean): string {
    if (active) {
      return "inline-flex h-9 cursor-pointer items-center rounded-control border border-brand/40 bg-brand/10 px-3 text-xs font-medium text-brand-ink transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring dark:bg-brand/20";
    }
    return "inline-flex h-9 cursor-pointer items-center rounded-control border border-border bg-transparent px-3 text-xs font-medium text-muted-foreground transition-colors hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
  }

  function filterLabel(filter: TimingFilter): string {
    if (filter === "all") return locale === "ar" ? "الكل" : "All";
    return localized(SNIPPET_TIMING_LABELS[filter]);
  }

  function categoryLabel(category: CategoryFilter): string {
    if (category === "all") return locale === "ar" ? "كل الأقسام" : "All categories";
    return localized(SUNNAH_CATEGORY_LABELS[category]);
  }

  function matchesFilter(item: SunnahZikr, filter: TimingFilter): boolean {
    if (filter === "all") return true;
    if (filter === "morning-evening") {
      return item.timing.includes("morning-evening") || item.timing.includes("morning") || item.timing.includes("evening");
    }
    return item.timing.includes(filter);
  }

  function matchesQuery(item: SunnahZikr, query: string): boolean {
    if (query.length === 0) return true;
    const fields: string[] = [
      item.title.en,
      item.title.ar,
      item.arabic,
      item.translation.en,
      item.translation.ar,
      item.source.en,
      item.source.ar,
    ];
    if (item.note) {
      fields.push(item.note.en, item.note.ar);
    }
    if (item.steps) {
      for (const step of item.steps) {
        fields.push(step.arabic, step.translation.en, step.translation.ar);
      }
    }
    return fields.some((field) => normalizeSearch(field).includes(query));
  }

  function clearFilters(): void {
    activeFilter = "all";
    activeCategory = "all";
    searchQuery = "";
    combosOnly = false;
  }

  const normalizedQuery = $derived(normalizeSearch(searchQuery));
  const hasActiveFilters = $derived(
    activeFilter !== "all" || activeCategory !== "all" || normalizedQuery.length > 0 || combosOnly,
  );

  const filteredGroups = $derived.by(() => {
    const out: { category: SunnahZikrCategory; items: SunnahZikr[] }[] = [];
    for (const category of SUNNAH_CATEGORY_ORDER) {
      if (activeCategory !== "all" && category !== activeCategory) continue;
      const items = SUNNAH_AZKAR.filter((item) => {
        if (item.category !== category) return false;
        if (!matchesFilter(item, activeFilter)) return false;
        if (combosOnly && !item.isCombo) return false;
        return matchesQuery(item, normalizedQuery);
      });
      if (items.length > 0) out.push({ category, items });
    }
    return out;
  });

  const filteredCount = $derived(
    filteredGroups.reduce((sum, group) => sum + group.items.length, 0),
  );

  function isOpenCount(item: SunnahZikr): boolean {
    return item.countLabel !== undefined && item.count <= 1;
  }

  function countLimit(item: SunnahZikr): number {
    return isOpenCount(item) ? SUNNAH_COUNT_MAX : item.count;
  }

  function currentCount(item: SunnahZikr): number {
    return Math.min(sunnahCounts.count(item.id), countLimit(item));
  }

  function isDone(item: SunnahZikr): boolean {
    if (isOpenCount(item)) return false;
    return currentCount(item) >= item.count;
  }

  async function copyArabic(item: SunnahZikr): Promise<void> {
    try {
      await navigator.clipboard.writeText(item.arabic);
      copiedId = item.id;
      window.setTimeout(() => {
        if (copiedId === item.id) copiedId = null;
      }, 1500);
    } catch {
      copiedId = null;
    }
  }

  function countBadgeLabel(item: SunnahZikr): string | null {
    if (item.countLabel) return localized(item.countLabel);
    if (item.count > 1) return `${item.count}×`;
    return null;
  }

  function counterButtonLabel(item: SunnahZikr): string {
    const cur = currentCount(item);
    if (isOpenCount(item)) return `${cur}`;
    return `${cur} / ${item.count}`;
  }

  function copyTooltipLabel(id: string): string {
    if (copiedId === id) return locale === "ar" ? "تم النسخ" : "Copied";
    return locale === "ar" ? "نسخ النص العربي" : "Copy Arabic text";
  }

  function cardClass(done: boolean): string {
    if (done) {
      return "flex flex-col justify-between gap-4 rounded-card border border-brand/40 bg-brand/5 p-6 transition-colors dark:bg-brand/10";
    }
    return "flex flex-col justify-between gap-4 rounded-card border border-border bg-transparent p-6 transition-colors hover:border-border-strong";
  }

  function counterClass(done: boolean): string {
    if (done) {
      return "inline-flex h-9 min-w-20 cursor-pointer items-center justify-center gap-2 rounded-control border border-brand/40 bg-brand/15 px-3 text-xs font-medium text-brand-ink tabular-nums transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring dark:bg-brand/20";
    }
    return "inline-flex h-9 min-w-20 cursor-pointer items-center justify-center gap-2 rounded-control border border-border bg-transparent px-3 text-xs font-medium text-foreground tabular-nums transition-colors hover:border-border-strong hover:bg-foreground/[0.03] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
  }
</script>

<TooltipProvider delayDuration={300}>
  <div class="flex flex-col gap-8">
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
            placeholder={locale === "ar"
              ? "ابحث بالذكر أو العنوان أو المصدر..."
              : "Search Arabic text, title, or source..."}
            aria-label={locale === "ar" ? "بحث في الأذكار النبوية" : "Search Prophetic azkar"}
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
                    aria-label={locale === "ar" ? "مسح البحث" : "Clear search"}
                    onclick={() => (searchQuery = "")}
                  >
                    <Icon name="x" size={14} />
                  </Button>
                {/snippet}
              </TooltipTrigger>
              <TooltipContent>{locale === "ar" ? "مسح البحث" : "Clear search"}</TooltipContent>
            </Tooltip>
          {/if}
        </div>

        <button
          type="button"
          aria-pressed={combosOnly}
          onclick={() => (combosOnly = !combosOnly)}
          class={pillClass(combosOnly)}
        >
          {locale === "ar" ? "مجموعات فقط" : "Combos only"}
        </button>

        <span class="text-xs text-muted-foreground tabular-nums">
          {locale === "ar"
            ? `${filteredCount} من ${SUNNAH_AZKAR.length}`
            : `${filteredCount} of ${SUNNAH_AZKAR.length}`}
        </span>

        {#if hasActiveFilters}
          <Button
            type="button"
            variant="outline"
            size="sm"
            class="h-9 rounded-control px-3 text-xs"
            onclick={clearFilters}
          >
            {locale === "ar" ? "مسح التصفية" : "Clear filters"}
          </Button>
        {/if}
      </div>

      <nav
        aria-label={locale === "ar" ? "تصفية حسب القسم" : "Filter by category"}
        class="flex flex-wrap items-center gap-2"
      >
        {#each CATEGORY_OPTIONS as category (category)}
          <button
            type="button"
            aria-pressed={activeCategory === category}
            onclick={() => (activeCategory = category)}
            class={pillClass(activeCategory === category)}
          >
            {categoryLabel(category)}
          </button>
        {/each}
      </nav>

      <nav
        aria-label={locale === "ar" ? "تصفية حسب الوقت" : "Filter by time"}
        class="flex flex-wrap items-center gap-2"
      >
        {#each FILTER_OPTIONS as filter (filter)}
          <button
            type="button"
            aria-pressed={activeFilter === filter}
            onclick={() => (activeFilter = filter)}
            class={pillClass(activeFilter === filter)}
          >
            {filterLabel(filter)}
          </button>
        {/each}
      </nav>
    </div>

    {#if filteredGroups.length === 0}
      <div class="flex flex-col items-center justify-center gap-4 rounded-card border border-border bg-transparent p-12 text-center">
        <p class="text-sm text-muted-foreground">
          {locale === "ar"
            ? "لا توجد أذكار مطابقة للتصفية الحالية."
            : "No Prophetic azkar match the current filters."}
        </p>
        <Button
          type="button"
          variant="outline"
          class="h-9 rounded-control px-4 text-sm"
          onclick={clearFilters}
        >
          {locale === "ar" ? "مسح التصفية" : "Clear filters"}
        </Button>
      </div>
    {:else}
      {#each filteredGroups as group (group.category)}
        <section class="flex flex-col gap-4" aria-labelledby="sunnah-{group.category}">
          <div class="flex items-baseline justify-between gap-4 border-b border-reader-divider pb-3">
            <h2 id="sunnah-{group.category}" class="text-sm font-medium text-muted-foreground">
              {localized(SUNNAH_CATEGORY_LABELS[group.category])}
            </h2>
            <span class="text-xs text-muted-foreground tabular-nums">{group.items.length}</span>
          </div>

          <ul class="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {#each group.items as item (item.id)}
              {const done = $derived(isDone(item))}
              {const pinned = $derived(findZikrCard(item) !== undefined)}
              <li class={cardClass(done)}>
                <div class="flex flex-col gap-4">
                  <div class="flex flex-wrap items-start justify-between gap-2">
                    <div class="flex min-w-0 flex-1 flex-col gap-1">
                      <h3 class="text-base font-medium text-foreground">
                        {localized(item.title)}
                      </h3>
                      <p class="text-xs text-muted-foreground">{localized(item.source)}</p>
                    </div>
                    <div class="flex flex-wrap items-center gap-2">
                      {#if item.isCombo}
                        <Tag tone="brand">{locale === "ar" ? "مجموعة" : "Combo"}</Tag>
                      {/if}
                      {#if countBadgeLabel(item)}
                        <Tag class="border border-border bg-transparent text-muted-foreground tabular-nums">
                          {countBadgeLabel(item)}
                        </Tag>
                      {/if}
                    </div>
                  </div>

                  <p
                    dir="rtl"
                    lang="ar"
                    class="text-start text-section text-quran-foreground"
                    style="font-family: var(--font-arabic); line-height: 2"
                  >
                    {item.arabic}
                  </p>

                  <p class="text-sm text-foreground-secondary">
                    {localized(item.translation)}
                  </p>

                  {#if item.steps && item.steps.length > 0}
                    <ul class="flex flex-col gap-3 border-t border-reader-divider pt-3">
                      {#each item.steps as step (step.arabic)}
                        <li class="flex flex-col gap-1">
                          <div class="flex items-start justify-between gap-3">
                            <span
                              dir="rtl"
                              lang="ar"
                              class="min-w-0 flex-1 text-start text-base text-foreground"
                              style="font-family: var(--font-arabic); line-height: 2"
                            >
                              {step.arabic}
                            </span>
                            <span class="shrink-0 rounded-control border border-border px-2 py-1 text-xs font-medium text-muted-foreground tabular-nums">
                              {step.count}×
                            </span>
                          </div>
                          <span class="text-xs text-muted-foreground">
                            {localized(step.translation)}
                          </span>
                        </li>
                      {/each}
                    </ul>
                  {/if}

                  {#if item.note}
                    <p class="text-xs text-muted-foreground">{localized(item.note)}</p>
                  {/if}
                </div>

                <div class="flex flex-wrap items-center justify-between gap-3 border-t border-reader-divider pt-4">
                  <div class="flex flex-wrap items-center gap-2">
                    {#each item.timing as slot (slot)}
                      <Tag class="border border-border bg-transparent text-muted-foreground">
                        {localized(SNIPPET_TIMING_LABELS[slot])}
                      </Tag>
                    {/each}
                  </div>

                  <div class="flex items-center gap-2">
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
                            onclick={() => toggleZikrCard(item)}
                          >
                            <Icon name={pinned ? "bookmark-fill" : "bookmark"} size={14} />
                          </Button>
                        {/snippet}
                      </TooltipTrigger>
                      <TooltipContent>{bookmarkTooltip(pinned)}</TooltipContent>
                    </Tooltip>

                    <Tooltip>
                      <TooltipTrigger>
                        {#snippet child({ props })}
                          <Button
                            {...props}
                            type="button"
                            variant="outline"
                            size="icon"
                            class="size-9 rounded-control"
                            aria-label={locale === "ar" ? "نسخ النص العربي" : "Copy Arabic text"}
                            onclick={() => void copyArabic(item)}
                          >
                            <Icon name={copiedId === item.id ? "check" : "copy"} size={14} />
                          </Button>
                        {/snippet}
                      </TooltipTrigger>
                      <TooltipContent>{copyTooltipLabel(item.id)}</TooltipContent>
                    </Tooltip>

                    {#if currentCount(item) > 0}
                      <Tooltip>
                        <TooltipTrigger>
                          {#snippet child({ props })}
                            <Button
                              {...props}
                              type="button"
                              variant="outline"
                              size="icon"
                              class="size-9 rounded-control"
                              aria-label={locale === "ar" ? "إعادة العد" : "Reset count"}
                              onclick={() => sunnahCounts.reset(item.id)}
                            >
                              <RotateCcw class="size-4" aria-hidden="true" />
                            </Button>
                          {/snippet}
                        </TooltipTrigger>
                        <TooltipContent>{locale === "ar" ? "إعادة العد" : "Reset count"}</TooltipContent>
                      </Tooltip>
                    {/if}

                    <button
                      type="button"
                      onclick={() => sunnahCounts.increment(item.id, countLimit(item))}
                      aria-label={locale === "ar" ? `تسبيح ${counterButtonLabel(item)}` : `Count ${counterButtonLabel(item)}`}
                      class={counterClass(done)}
                    >
                      {#if done}
                        <Icon name="check" size={14} />
                      {/if}
                      <span>{counterButtonLabel(item)}</span>
                    </button>
                  </div>
                </div>
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    {/if}
  </div>
</TooltipProvider>
