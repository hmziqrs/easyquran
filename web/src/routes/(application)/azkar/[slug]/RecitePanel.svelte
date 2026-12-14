<script lang="ts">
  import { Tag } from "@hmziqrs/brand-svelte";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import {
    reader_cards_open,
    reader_cards_plus_one,
    reader_cards_target_done,
    reader_zikr_all_done,
    reader_zikr_next,
    reader_zikr_of_target,
    reader_zikr_progress_label,
    reader_zikr_target_announced,
  } from "#lib/i18n/m/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { cardDetailHref, cardEntryAttrs, tileCopyFor } from "#lib/home/card-copy.js";
  import { homeCards, type SnippetCard } from "#lib/home/cards.svelte.js";
  import { isTargetDone, nextZikrCard } from "#lib/home/next-zikr.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import { Icon } from "#lib/components/icon/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";

  let { card, quranData }: { card: SnippetCard; quranData: QuranData | undefined } = $props();

  const locale = appLocale();
  const msgOptions = { locale };

  const done = $derived(isTargetDone(card));

  // svelte-ignore state_referenced_locally -- the frozen initial read is the point: the arrival count must never track later recites.
  const arrivalCount = card.count;

  let reachedAt = $state<number | null>(null);
  $effect(() => {
    if (done) {
      if (reachedAt === null) reachedAt = card.count;
    } else {
      reachedAt = null;
    }
  });

  function announcedCopy(): string {
    const at = reachedAt;
    const target = card.target;
    if (at === null || target === undefined) return "";
    return reader_zikr_target_announced({ count: at, target }, msgOptions);
  }

  const next = $derived(nextZikrCard(homeCards.list, { id: card.id, slug: card.slug }));
  const nextView = $derived(next === null ? null : tileCopyFor(next, quranData, locale));
  const nextHref = $derived.by<`/${string}` | null>(() => {
    if (next === null || nextView === null) return null;
    return nextView.href;
  });
  const nextTitle = $derived(next === null || nextView === null ? "" : nextView.title);
  const nextRevealed = $derived(card.target === undefined ? card.count !== arrivalCount : done);
</script>

<TooltipProvider delayDuration={300}>
<div
  class="zikr-panel flex flex-col gap-4 rounded-card border p-6 transition-colors duration-150"
  class:zikr-reached={done}
  class:border-border-strong={done}
  class:border-border={done === false}
>
  <div class="flex items-center justify-between gap-3">
    <span class="flex items-baseline gap-2">
      <span class="text-3xl font-medium leading-none tracking-tight text-foreground tabular-nums">
        {card.count}
      </span>
      {#if card.target !== undefined && done === false}
        <span class="text-sm text-muted-foreground">
          {reader_zikr_of_target({ target: card.target }, msgOptions)}
        </span>
      {/if}
    </span>
    <div class="flex items-center gap-2">
      {#if done}
        <Tag tone="brand">
          <Icon name="check" size={12} />
          {reader_cards_target_done(undefined, msgOptions)}
        </Tag>
      {/if}
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <a
              {...props}
              {...cardEntryAttrs(card)}
              href={publicHref(cardDetailHref(card.id))}
              aria-label={`${reader_cards_open(undefined, msgOptions)}: ${card.slug}`}
              class="flex size-9 flex-none items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring rtl:[&>svg]:-scale-x-100"
            >
              <Icon name="arrow-right" size={16} />
            </a>
          {/snippet}
        </TooltipTrigger>
        <TooltipContent>{reader_cards_open(undefined, msgOptions)}</TooltipContent>
      </Tooltip>
    </div>
  </div>

  {#if reachedAt !== null}
    <span role="status" class="sr-only">{announcedCopy()}</span>
  {/if}

  {#if card.target !== undefined}
    {@const fraction = Math.min(1, card.count / card.target)}
    <div
      class="h-px w-full overflow-hidden rounded-pill bg-border"
      role="progressbar"
      aria-label={reader_zikr_progress_label(undefined, msgOptions)}
      aria-valuemin={0}
      aria-valuenow={card.count}
      aria-valuemax={card.target}
    >
      <div class="h-full bg-primary" style:width="{Math.round(fraction * 100)}%"></div>
    </div>
  {/if}

  <div class="flex flex-col gap-3">
    <button
      type="button"
      aria-label={`${reader_cards_plus_one(undefined, msgOptions)}: ${card.slug}`}
      onclick={() => homeCards.increment(card.id)}
      class="flex h-11 w-full cursor-pointer touch-manipulation items-center justify-center gap-2 rounded-control border px-6 text-sm font-medium transition-colors duration-150 ease-out focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring {done
        ? 'border-transparent bg-primary-soft text-brand-ink hover:bg-primary/15'
        : 'border-border text-foreground hover:border-border-strong hover:bg-surface-hover'}"
    >
      <Icon name="plus" size={14} />
      {reader_cards_plus_one(undefined, msgOptions)}
    </button>

    {#if nextRevealed && next !== null && nextHref !== null}
      <a
        {...cardEntryAttrs(next)}
        href={publicHref(nextHref)}
        data-next-zikr
        data-sveltekit-preload-data="hover"
        class="flex min-h-9 w-full cursor-pointer items-center justify-between gap-2 rounded-control border px-4 py-2 text-sm font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring rtl:[&>svg]:-scale-x-100 {done
          ? 'border-transparent bg-primary-soft text-brand-ink hover:bg-primary/15'
          : 'border-border text-foreground-secondary hover:border-border-strong hover:text-foreground'}"
      >
        <span class="min-w-0 truncate">{reader_zikr_next({ title: nextTitle }, msgOptions)}</span>
        <Icon name="arrow-right" size={16} />
      </a>
    {:else if done && next === null}
      <p class="text-center text-xs text-muted-foreground">
        {reader_zikr_all_done(undefined, msgOptions)}
      </p>
    {/if}
  </div>
</div>
</TooltipProvider>

<style>
  .zikr-reached {
    animation: zikr-reach 350ms ease-out;
  }

  @keyframes zikr-reach {
    0% {
      background-color: var(--primary-soft);
    }

    100% {
      background-color: transparent;
    }
  }
</style>
