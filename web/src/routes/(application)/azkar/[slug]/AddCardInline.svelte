<script lang="ts">
  import { tick } from "svelte";
  import { toast } from "svelte-sonner";

  import { appLocale } from "#lib/i18n/app-locale.js";
  import {
    reader_cards_add,
    reader_cards_added,
    reader_cards_cancel,
    reader_cards_full,
    reader_cards_target_label,
    reader_zikr_add_confirm,
    reader_zikr_target_down,
    reader_zikr_target_up,
  } from "#lib/i18n/m/reader.js";
  import { homeCards, newCardId, nowStamp, type SnippetCard } from "#lib/home/cards.svelte.js";
  import { Icon } from "#lib/components/icon/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";

  let {
    slug,
    getSourceId,
    onAdded,
  }: {
    slug: string;
    getSourceId: () => string | null;
    onAdded?: (id: string) => void;
  } = $props();

  const locale = appLocale();
  const msgOptions = { locale };

  const FORM_ID = "azkar-add-card-form";
  const TARGET_MIN = 1;
  const TARGET_MAX = 10_000;
  const TARGET_FIRST = 33;

  let open = $state(false);
  let storeFull = $state(false);
  let target: number | undefined = $state(undefined);
  let pill = $state<HTMLButtonElement | null>(null);
  let stepUp = $state<HTMLButtonElement | null>(null);

  function openForm(): void {
    storeFull = false;
    open = true;
    void tick().then(() => stepUp?.focus());
  }

  function closeForm(): void {
    open = false;
    target = undefined;
    pill?.focus();
  }

  function collapse(): void {
    open = false;
    target = undefined;
  }

  function toggleForm(): void {
    if (open) closeForm();
    else openForm();
  }

  function increase(): void {
    if (target === undefined) {
      target = TARGET_FIRST;
      return;
    }
    target = Math.min(TARGET_MAX, target + 1);
  }

  function decrease(): void {
    if (target === undefined) return;
    target = Math.max(TARGET_MIN, target - 1);
  }

  function addCard(): void {
    const card: SnippetCard = {
      id: newCardId(),
      kind: "snippet",
      slug,
      sourceId: getSourceId(),
      count: 0,
      target,
      createdAt: nowStamp(),
    };
    if (homeCards.add(card) === false) {
      storeFull = true;
      return;
    }
    toast(reader_cards_added(undefined, msgOptions), { duration: 4000 });
    onAdded?.(card.id);
    collapse();
  }

  function valueLabel(): string {
    if (target === undefined) return "—";
    return String(target);
  }

  function onWindowKeydown(event: KeyboardEvent): void {
    if (!open || event.isComposing) return;
    if (event.key === "Escape") {
      event.preventDefault();
      closeForm();
    }
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

<button
  type="button"
  bind:this={pill}
  data-add-card
  aria-expanded={open}
  aria-controls={FORM_ID}
  onclick={toggleForm}
  class="flex h-9 w-full cursor-pointer touch-manipulation items-center justify-center gap-2 rounded-control border px-4 text-sm font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring {open
    ? 'border-border-strong text-foreground'
    : 'border-border text-foreground-secondary hover:border-border-strong hover:bg-surface-hover hover:text-foreground'}"
>
  <Icon name="plus" size={14} />
  {reader_cards_add(undefined, msgOptions)}
</button>

<TooltipProvider delayDuration={300}>
  <div
    id={FORM_ID}
    hidden={!open}
    class="mt-3 flex flex-col gap-4 rounded-card border border-border p-6"
  >
    <div class="flex items-center justify-between gap-3">
      <span class="text-sm font-medium text-muted-foreground">
        {reader_cards_target_label(undefined, msgOptions)}
      </span>
      <span class="text-3xl font-medium leading-none tracking-tight text-foreground tabular-nums">
        {valueLabel()}
      </span>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <button
              {...props}
              type="button"
              aria-label={reader_zikr_target_down(undefined, msgOptions)}
              disabled={target === undefined || target <= TARGET_MIN}
              onclick={decrease}
              class="flex size-9 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control border border-border text-foreground-secondary transition-colors duration-150 hover:border-border-strong hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:pointer-events-none disabled:opacity-40"
            >
              <Icon name="minus" size={16} />
            </button>
          {/snippet}
        </TooltipTrigger>
        <TooltipContent>{reader_zikr_target_down(undefined, msgOptions)}</TooltipContent>
      </Tooltip>
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <button
              {...props}
              type="button"
              bind:this={stepUp}
              aria-label={reader_zikr_target_up(undefined, msgOptions)}
              disabled={target !== undefined && target >= TARGET_MAX}
              onclick={increase}
              class="flex size-9 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control border border-border text-foreground-secondary transition-colors duration-150 hover:border-border-strong hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:pointer-events-none disabled:opacity-40"
            >
              <Icon name="plus" size={16} />
            </button>
          {/snippet}
        </TooltipTrigger>
        <TooltipContent>{reader_zikr_target_up(undefined, msgOptions)}</TooltipContent>
      </Tooltip>
      <button
        type="button"
        onclick={addCard}
        class="ms-auto flex h-9 min-w-24 flex-1 cursor-pointer touch-manipulation items-center justify-center gap-2 rounded-control bg-primary px-4 text-sm font-medium text-primary-foreground transition-colors duration-150 hover:bg-primary-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring sm:flex-none"
      >
        {reader_zikr_add_confirm(undefined, msgOptions)}
      </button>
      <button
        type="button"
        onclick={closeForm}
        class="flex h-9 flex-none cursor-pointer touch-manipulation items-center rounded-control px-4 text-sm font-medium text-muted-foreground transition-colors duration-150 hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
      >
        {reader_cards_cancel(undefined, msgOptions)}
      </button>
    </div>
    {#if storeFull}
      <p role="alert" class="text-xs text-danger">
        {reader_cards_full(undefined, msgOptions)}
      </p>
    {/if}
  </div>
</TooltipProvider>
