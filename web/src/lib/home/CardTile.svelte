<script lang="ts">
  import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
  import { goto } from "$app/navigation";

  import { appLocale } from "#lib/i18n/app-locale.js";
  import {
    reader_cards_duplicate,
    reader_cards_edit_title,
    reader_cards_full,
    reader_cards_menu,
    reader_cards_open,
    reader_cards_plus_one,
    reader_cards_remove,
    reader_cards_reset,
    reader_cards_target_done,
    reader_cards_kind_surah,
    reader_widget_daily_ayah_open,
    reader_zikr_of_target,
  } from "#lib/i18n/m/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { homeCards, type HomeCard } from "#lib/home/cards.svelte.js";
  import { cardDetailHref, scheduleBadgeCopy, cardEntryAttrs, tileCopyFor } from "#lib/home/card-copy.js";
  import { armCardUndo } from "#lib/home/card-undo.svelte.js";
  import { slotStateFor } from "#lib/home/schedule.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import { Icon } from "#lib/components/index.js";
  import { iconButtonVariants } from "#lib/components/ui/icon-button/icon-button-variants.js";

  interface Props {
    card: HomeCard;
    quranData: QuranData | undefined;
    menu?: boolean;
    onEdit?: (card: HomeCard) => void;
  }

  let { card, quranData, menu = false, onEdit }: Props = $props();

  const locale = appLocale();
  const msgOptions = { locale };

  const view = $derived(tileCopyFor(card, quranData, locale));
  const done = $derived(card.target !== undefined && card.count >= card.target);

  const metaVisible = $derived(
    view.meta.length > 0 &&
      !(card.kind === "surah" && view.meta === reader_cards_kind_surah(undefined, msgOptions)),
  );

  interface ScheduleBadge {
    readonly due: boolean;
    readonly label: string;
  }

  const badge = $derived.by<ScheduleBadge | null>(() => {
    if (done) return null;
    const schedule = card.schedule;
    if (schedule === undefined || schedule.length === 0) return null;
    const state = slotStateFor(schedule, Date.now());
    return state === null ? null : scheduleBadgeCopy(state, locale);
  });

  let duplicateFull = $state(false);

  function openDetails(): void {
    void goto(publicHref(cardDetailHref(card.id)));
  }

  function editCard(): void {
    const handler = onEdit;
    if (handler === undefined) return;
    handler(card);
  }

  function duplicateCard(event: Event): void {
    if (homeCards.duplicate(card.id) === false) {
      duplicateFull = true;
      event.preventDefault();
    }
  }

  function resetCard(): void {
    if (card.count === 0) return;
    homeCards.reset(card.id);
  }

  function removeCard(): void {
    armCardUndo(card);
    homeCards.remove(card.id);
  }

  const plusLabel = $derived(`${reader_cards_plus_one(undefined, msgOptions)}: ${view.title}`);
</script>

<div
  class="relative flex h-full flex-col justify-between gap-4 rounded-card p-6 ring-1 transition-shadow {done
    ? 'ring-primary'
    : 'ring-foreground/10 hover:ring-foreground/25'}"
>
  <div class="flex flex-col gap-1">
    <div class="flex items-start justify-between gap-3">
      <div class="min-w-0 flex-1">
        {#if view.href !== null}
          <a
            {...cardEntryAttrs(card)}
            href={publicHref(view.href)}
            data-sveltekit-preload-data="hover"
            class="block truncate rounded-control text-lg font-medium text-foreground transition-colors hover:text-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
          >
            {view.title}
          </a>
        {:else if view.arabicTitle}
          <span
            lang="ar"
            dir="rtl"
            class="block truncate font-arabic text-[21px] leading-[2.1] text-foreground"
            >{view.title}</span
          >
        {:else}
          <span class="block truncate text-lg font-medium text-foreground">{view.title}</span>
        {/if}
      </div>

      {#if menu}
        <DropdownMenu.Root>
          <DropdownMenu.Trigger
            aria-label={reader_cards_menu(undefined, msgOptions)}
            class="-me-2 -mt-1 {iconButtonVariants({ variant: "ghost", size: "sm" })}"
          >
            <Icon name="dots" size={18} />
          </DropdownMenu.Trigger>
          <DropdownMenu.Content sideOffset={4} align="end">
            {#if duplicateFull}
              <p role="alert" class="px-3 py-2 text-xs text-danger">
                {reader_cards_full(undefined, msgOptions)}
              </p>
            {/if}
            <DropdownMenu.Group>
              <DropdownMenu.Item onSelect={openDetails}>
                {reader_cards_open(undefined, msgOptions)}
              </DropdownMenu.Item>
              {#if onEdit !== undefined}
                <DropdownMenu.Item onSelect={editCard}>
                  {reader_cards_edit_title(undefined, msgOptions)}
                </DropdownMenu.Item>
              {/if}
              <DropdownMenu.Item onSelect={duplicateCard}>
                {reader_cards_duplicate(undefined, msgOptions)}
              </DropdownMenu.Item>
            </DropdownMenu.Group>
            <DropdownMenu.Separator />
            <DropdownMenu.Group>
              <DropdownMenu.Item disabled={card.count === 0} onSelect={resetCard}>
                {reader_cards_reset(undefined, msgOptions)}
              </DropdownMenu.Item>
              <DropdownMenu.Item variant="destructive" onSelect={removeCard}>
                {reader_cards_remove(undefined, msgOptions)}
              </DropdownMenu.Item>
            </DropdownMenu.Group>
          </DropdownMenu.Content>
        </DropdownMenu.Root>
      {:else if view.href !== null}
        <a
          {...cardEntryAttrs(card)}
          href={publicHref(view.href)}
          data-sveltekit-preload-data="hover"
          aria-label={`${reader_widget_daily_ayah_open(undefined, msgOptions)}: ${view.title}`}
          title={reader_widget_daily_ayah_open(undefined, msgOptions)}
          class="-me-2 -mt-1 flex size-8 flex-none items-center justify-center rounded-button text-muted-foreground transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring rtl:[&>svg]:-scale-x-100"
        >
          <Icon name="arrow-right" size={16} />
        </a>
      {/if}
    </div>

    {#if metaVisible || badge !== null}
      <div class="flex items-center justify-between gap-2">
        {#if metaVisible}
          <span class="min-w-0 truncate text-sm text-muted-foreground">{view.meta}</span>
        {:else}
          <span class="min-w-0 flex-1"></span>
        {/if}
        {#if badge !== null}
          <span
            class="flex flex-none items-center rounded-pill border px-2 py-1 text-xs font-medium"
            class:border-primary={badge.due}
            class:text-primary={badge.due}
            class:border-border={!badge.due}
            class:text-muted-foreground={!badge.due}
          >
            {badge.label}
          </span>
        {/if}
      </div>
    {/if}
  </div>

  <div class="flex flex-col gap-3">
    <div class="flex items-baseline justify-between gap-3">
      <span class="flex items-baseline gap-2">
        <span class="text-section font-medium tabular-nums text-foreground">{card.count}</span>
        {#if card.target !== undefined && !done}
          <span class="text-sm text-muted-foreground"
            >{reader_zikr_of_target({ target: card.target }, msgOptions)}</span
          >
        {/if}
      </span>
      {#if done}
        <span class="flex flex-none items-center gap-1 text-sm font-medium text-primary">
          <Icon name="check" size={14} />
          {reader_cards_target_done(undefined, msgOptions)}
        </span>
      {/if}
    </div>

    {#if card.target !== undefined}
      {@const fraction = Math.min(1, card.count / card.target)}
      <div
        class="h-px w-full overflow-hidden rounded-pill bg-border"
        role="progressbar"
        aria-valuenow={card.count}
        aria-valuemax={card.target}
      >
        <div class="h-full bg-primary" style:width="{Math.round(fraction * 100)}%"></div>
      </div>
    {/if}

    <button
      type="button"
      aria-label={plusLabel}
      onclick={() => homeCards.increment(card.id)}
      class="flex h-10 w-full cursor-pointer touch-manipulation items-center justify-center gap-2 rounded-button border text-sm font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring {done
        ? 'border-transparent bg-primary-soft text-primary hover:bg-primary-hover/10'
        : 'border-border text-foreground-secondary hover:border-border-strong hover:text-foreground'}"
    >
      <Icon name="plus" size={14} />
      {reader_cards_plus_one(undefined, msgOptions)}
    </button>
  </div>
</div>
