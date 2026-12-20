<script lang="ts">
  import PagerLink from "@hmziqrs/brand-svelte/components/pager-link.svelte";
  import IconTile from "@hmziqrs/brand-svelte/components/icon-tile.svelte";
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";

  import { loadQuranData, peekQuranData } from "#lib/data/quran-data-client.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { yoursPageHref } from "#lib/i18n/reader.js";
  import { peekTranslationName } from "#lib/quran/catalogue.js";
  import {
    reader_cards_activity,
    reader_cards_back,
    reader_cards_contents,
    reader_cards_duplicate,
    reader_cards_edit_title,
    reader_cards_full,
    reader_cards_last_recited,
    reader_cards_never,
    reader_cards_not_found,
    reader_cards_plus_one,
    reader_cards_remove,
    reader_cards_reset,
    reader_cards_schedule,
    reader_cards_schedule_empty,
    reader_cards_streak_best,
    reader_cards_streak_current,
    reader_cards_streak_day,
    reader_cards_streak_days,
    reader_cards_stats_month,
    reader_cards_stats_today,
    reader_cards_stats_total,
    reader_cards_stats_week,
    reader_cards_target_done,
    reader_cards_translation_arabic,
  } from "#lib/i18n/m/reader.js";
  import { Container, Icon, Seo } from "#lib/components/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Skeleton } from "#lib/components/ui/skeleton/index.js";
  import { homeCards, type HomeCard } from "#lib/home/cards.svelte.js";
  import {
    cardContents,
    cardEntryAttrs,
    scheduleBadgeCopy,
    tileCopyFor,
    yoursBackHref,
    type TileCopy,
  } from "#lib/home/card-copy.js";
  import { cardStats, type CardStats } from "#lib/home/card-stats.js";
  import CardForm from "#lib/home/CardForm.svelte";
  import { armCardUndo } from "#lib/home/card-undo.svelte.js";
  import { slotStateFor } from "#lib/home/schedule.js";

  const locale = appLocale();
  const msgOptions = { locale };
  const copy = getReaderUiCopy(locale);

  const h = {
    back: reader_cards_back(undefined, msgOptions),
    notFound: reader_cards_not_found(undefined, msgOptions),
    contents: reader_cards_contents(undefined, msgOptions),
    schedule: reader_cards_schedule(undefined, msgOptions),
    scheduleEmpty: reader_cards_schedule_empty(undefined, msgOptions),
    edit: reader_cards_edit_title(undefined, msgOptions),
    duplicate: reader_cards_duplicate(undefined, msgOptions),
    reset: reader_cards_reset(undefined, msgOptions),
    remove: reader_cards_remove(undefined, msgOptions),
    full: reader_cards_full(undefined, msgOptions),
    recite: reader_cards_plus_one(undefined, msgOptions),
    targetDone: reader_cards_target_done(undefined, msgOptions),
    activity: reader_cards_activity(undefined, msgOptions),
    never: reader_cards_never(undefined, msgOptions),
    lastRecited: reader_cards_last_recited(undefined, msgOptions),
    translationArabic: reader_cards_translation_arabic(undefined, msgOptions),
    stats: {
      total: reader_cards_stats_total(undefined, msgOptions),
      today: reader_cards_stats_today(undefined, msgOptions),
      week: reader_cards_stats_week(undefined, msgOptions),
      month: reader_cards_stats_month(undefined, msgOptions),
    },
    streaks: {
      current: reader_cards_streak_current(undefined, msgOptions),
      best: reader_cards_streak_best(undefined, msgOptions),
    },
  };

  const cardId = $derived(page.params.id ?? "");

  let mounted = $state(false);
  let quranData = $state<QuranData | undefined>(peekQuranData());

  const card = $derived(mounted ? homeCards.list.find((entry) => entry.id === cardId) : undefined);
  const view = $derived.by<TileCopy | null>(() => {
    const current = card;
    return current === undefined ? null : tileCopyFor(current, quranData, locale);
  });
  const stats = $derived.by<CardStats | null>(() => {
    const current = card;
    return current === undefined ? null : cardStats(current, Date.now());
  });
  const rows = $derived.by<ReturnType<typeof cardContents>>(() => {
    const current = card;
    return current === undefined ? [] : cardContents(current, quranData, locale);
  });
  const scheduleSlots = $derived(card?.schedule ?? []);
  const done = $derived(card !== undefined && card.target !== undefined && card.count >= card.target);

  interface BadgeCopy {
    readonly due: boolean;
    readonly label: string;
  }

  const badge = $derived.by<BadgeCopy | null>(() => {
    if (card === undefined || done) return null;
    const schedule = card.schedule;
    if (schedule === undefined || schedule.length === 0) return null;
    const state = slotStateFor(schedule, Date.now());
    return state === null ? null : scheduleBadgeCopy(state, locale);
  });

  function needsQuranData(current: HomeCard): boolean {
    if (current.kind === "surah" || current.kind === "ayah" || current.kind === "range") return true;
    if (current.kind === "collection") return current.items.some((item) => !("slug" in item));
    return false;
  }
  const contentsLoading = $derived(
    card !== undefined && quranData === undefined && needsQuranData(card),
  );

  const translationLabel = $derived.by<string>(() => {
    const current = card;
    if (current === undefined) return "";
    let sourceId: string | null = null;
    if (current.kind === "collection") sourceId = current.items[0]?.sourceId ?? null;
    else if (current.kind !== "zikr") sourceId = current.sourceId;
    const name = sourceId === null ? null : peekTranslationName(sourceId);
    if (name === null) return h.translationArabic;
    return name;
  });

  function streakDays(count: number): string {
    const message = count === 1 ? reader_cards_streak_day : reader_cards_streak_days;
    return message({ count }, msgOptions);
  }

  function formatDate(ms: number): string {
    return new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(new Date(ms));
  }

  function formatStamp(iso: string): string {
    const ms = Date.parse(iso);
    if (Number.isNaN(ms)) return iso;
    return formatDate(ms);
  }

  const FORM_ID = "card-edit-form";
  let showForm = $state(false);
  let duplicateFailed = $state(false);
  let editButton = $state<HTMLButtonElement | null>(null);

  function closeForm(): void {
    showForm = false;
    editButton?.focus();
  }

  function toggleForm(): void {
    if (showForm) {
      closeForm();
      return;
    }
    duplicateFailed = false;
    showForm = true;
  }

  function recite(): void {
    homeCards.increment(cardId);
  }

  function duplicateCard(): void {
    duplicateFailed = homeCards.duplicate(cardId) === false;
  }

  function resetCount(): void {
    const current = card;
    if (current === undefined || current.count === 0) return;
    homeCards.reset(current.id);
  }

  function removeCard(): void {
    const current = card;
    if (current === undefined) return;
    armCardUndo(current);
    homeCards.remove(current.id);
    void goto(yoursBackHref());
  }

  onMount(() => {
    mounted = true;
    homeCards.hydrate();
    if (peekQuranData() === undefined) {
      void loadQuranData().then(
        (data) => {
          quranData = data;
        },
        () => undefined,
      );
    }
  });
</script>

<svelte:head>
  <title>{view === null ? copy.seo.yoursTitle : `${view.title} · EasyQuran`}</title>
</svelte:head>

<Seo
  path={yoursPageHref()}
  title={copy.seo.yoursTitle}
  description={copy.seo.yoursDescription}
  noindex
/>

<Container width="narrow" class="px-4 py-8 sm:px-6 md:py-12 lg:px-8">
  <div class="flex flex-col gap-6">
    {#if !mounted}
      <div class="flex flex-col gap-3" aria-busy="true">
        <Skeleton class="h-8 w-40 rounded-control" />
        <Skeleton class="h-14 w-full rounded-card" />
        <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
          <Skeleton class="h-20 w-full rounded-card" />
          <Skeleton class="h-20 w-full rounded-card" />
          <Skeleton class="h-20 w-full rounded-card" />
          <Skeleton class="h-20 w-full rounded-card" />
        </div>
        <Skeleton class="h-24 w-full rounded-card" />
      </div>
    {:else if card === undefined}
      <OutlineCard class="gap-4">
        <div class="flex items-center gap-4">
          <IconTile tone="brand">
            <Icon name="book" size={18} />
          </IconTile>
          <p class="text-body text-foreground-secondary">{h.notFound}</p>
        </div>
        <div>
          <PagerLink
            kind="prev"
            href={yoursBackHref()}
            label={h.back}
            data-sveltekit-preload-data="hover"
          />
        </div>
      </OutlineCard>
    {:else if view !== null && stats !== null}
      <PagerLink
        kind="prev"
        href={yoursBackHref()}
        label={h.back}
        data-sveltekit-preload-data="hover"
      />

      <div class="flex flex-wrap items-start justify-between gap-3">
        <div class="min-w-0 flex-1">
          <h1 class="text-section font-medium text-foreground">
            {#if view.arabicTitle}
              <span lang="ar" dir="rtl" class="arabic">{view.title}</span>
            {:else}
              {view.title}
            {/if}
          </h1>
          {#if view.meta.length > 0}
            <p class="mt-2 text-sm text-muted-foreground">{view.meta}</p>
          {/if}
        </div>
        {#if badge !== null}
          <Tag tone={badge.due ? "brand" : undefined}>{badge.label}</Tag>
        {/if}
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <Button
          type="button"
          bind:ref={editButton}
          aria-expanded={showForm}
          aria-controls={FORM_ID}
          variant="secondary"
          size="sm"
          onclick={toggleForm}
        >
          {h.edit}
        </Button>
        <Button type="button" variant="secondary" size="sm" onclick={duplicateCard}>
          {h.duplicate}
        </Button>
        <Button
          type="button"
          variant="secondary"
          size="sm"
          disabled={card.count === 0}
          onclick={resetCount}
        >
          {h.reset}
        </Button>
        <Button
          type="button"
          variant="secondary"
          size="sm"
          class="text-danger hover:text-danger"
          onclick={removeCard}
        >
          {h.remove}
        </Button>
      </div>

      {#if duplicateFailed}
        <Notice tone="destructive" role="alert" title={h.full} />
      {/if}

      {#if showForm}
        <div id={FORM_ID}>
          <CardForm quranData={quranData} initial={card} onClose={closeForm} />
        </div>
      {/if}

      <div class="flex flex-col gap-3">
        <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
          <OutlineCard class="gap-1 p-4">
            <span class="text-xs font-medium text-muted-foreground">{h.stats.total}</span>
            <span class="text-xl font-medium tabular-nums text-foreground">{stats.total}</span>
          </OutlineCard>
          <OutlineCard class="gap-1 p-4">
            <span class="text-xs font-medium text-muted-foreground">{h.stats.today}</span>
            <span class="text-xl font-medium tabular-nums text-foreground">{stats.today}</span>
          </OutlineCard>
          <OutlineCard class="gap-1 p-4">
            <span class="text-xs font-medium text-muted-foreground">{h.stats.week}</span>
            <span class="text-xl font-medium tabular-nums text-foreground">{stats.last7}</span>
          </OutlineCard>
          <OutlineCard class="gap-1 p-4">
            <span class="text-xs font-medium text-muted-foreground">{h.stats.month}</span>
            <span class="text-xl font-medium tabular-nums text-foreground">{stats.last30}</span>
          </OutlineCard>
        </div>
        <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
          <OutlineCard class="gap-1 p-4">
            <span class="text-xs font-medium text-muted-foreground">{h.streaks.current}</span>
            <span class="text-xl font-medium tabular-nums text-foreground"
              >{streakDays(stats.currentStreak)}</span
            >
          </OutlineCard>
          <OutlineCard class="gap-1 p-4">
            <span class="text-xs font-medium text-muted-foreground">{h.streaks.best}</span>
            <span class="text-xl font-medium tabular-nums text-foreground"
              >{streakDays(stats.bestStreak)}</span
            >
          </OutlineCard>
          <OutlineCard class="col-span-2 gap-1 p-4 sm:col-span-2">
            <span class="text-xs font-medium text-muted-foreground">{h.lastRecited}</span>
            <span class="text-xl font-medium text-foreground"
              >{stats.lastRecitedAt === null ? h.never : formatDate(stats.lastRecitedAt)}</span
            >
          </OutlineCard>
        </div>
      </div>

      <Button
        type="button"
        variant={done ? "primary" : "secondary"}
        class="w-full flex-col gap-1 py-3"
        aria-label="{h.recite}: {view.title}"
        onclick={recite}
      >
        {#if done}
          <Icon name="check" size={18} />
          <span class="text-xs leading-none font-normal">{h.targetDone}</span>
        {:else}
          <span class="text-base leading-none" aria-hidden="true">+</span>
          <span class="text-xs leading-none tabular-nums font-normal">{card.count}</span>
        {/if}
      </Button>

      <section class="flex flex-col gap-2">
        <h2 class="text-sm font-medium text-muted-foreground">{h.activity}</h2>
        <div class="flex items-end gap-1" role="img" aria-label={h.activity}>
          {#each stats.activity30 as day (day.day)}
            <span
              aria-hidden="true"
              class={["h-2 flex-1 rounded-pill", day.count > 0 ? "bg-primary" : "bg-foreground/10"]}
            ></span>
          {/each}
        </div>
        <p class="sr-only">{h.stats.today}: {stats.today} · {h.stats.month}: {stats.last30}</p>
      </section>

      <section class="flex flex-col gap-3">
        <h2 class="text-sm font-medium text-muted-foreground">{h.contents}</h2>
        {#if contentsLoading}
          <ul class="divide-y divide-border overflow-hidden rounded-card border border-border" aria-busy="true">
            <li class="px-4 py-3 sm:px-6"><Skeleton class="h-11 w-full" /></li>
            <li class="px-4 py-3 sm:px-6"><Skeleton class="h-11 w-full" /></li>
          </ul>
        {:else}
          <ul class="divide-y divide-border overflow-hidden rounded-card border border-border">
            {#each rows as row, index (index)}
              <li>
                {#if row.href !== null}
                  <a
                    {...cardEntryAttrs(card, card.kind === "collection" ? card.items[index] : undefined)}
                    href={publicHref(row.href)}
                    data-sveltekit-preload-data="hover"
                    class="flex items-center gap-2 px-4 py-3 text-sm text-foreground transition-colors hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring sm:px-6"
                  >
                    {#if card.kind === "collection"}
                      <span aria-hidden="true" class="flex-none text-xs tabular-nums text-muted-foreground"
                        >{index + 1}.</span
                      >
                    {/if}
                    <span class="min-w-0 truncate">{row.label}</span>
                  </a>
                {:else if card.kind === "zikr"}
                  <span
                    lang="ar"
                    dir="rtl"
                    class="arabic block px-4 py-4 text-foreground sm:px-6"
                    >{row.label}</span
                  >
                {:else}
                  <span class="flex items-center gap-2 px-4 py-3 text-sm text-foreground sm:px-6">
                    {#if card.kind === "collection"}
                      <span aria-hidden="true" class="flex-none text-xs tabular-nums text-muted-foreground"
                        >{index + 1}.</span
                      >
                    {/if}
                    <span class="min-w-0 truncate">{row.label}</span>
                  </span>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      <section class="flex flex-col gap-3">
        <div class="flex items-center gap-2">
          <h2 class="text-sm font-medium text-muted-foreground">{h.schedule}</h2>
          {#if badge !== null}
            <Tag tone={badge.due ? "brand" : undefined}>{badge.label}</Tag>
          {/if}
        </div>
        {#if scheduleSlots.length === 0}
          <p class="text-sm text-muted-foreground">{h.scheduleEmpty}</p>
        {:else}
          <ul class="divide-y divide-border overflow-hidden rounded-card border border-border">
            {#each scheduleSlots as slotEntry (slotEntry.id)}
              <li class="flex items-center justify-between gap-3 px-4 py-3 text-sm sm:px-6">
                <span class="min-w-0 truncate text-foreground-secondary">{slotEntry.label}</span>
                <span class="flex-none text-foreground">{slotEntry.time}</span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      <p class="text-xs text-muted-foreground">
        {translationLabel} · {formatStamp(card.createdAt)}
      </p>
    {/if}
  </div>
</Container>
