<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { TranslationModal } from "#lib/components/translation/index.js";
  import { changeTypography } from "./typography-change";

  let {
    routeTranslationId = null,
    onStackChanged = null,
  }: {
    routeTranslationId?: string | null;
    onStackChanged?: (() => void) | null;
  } = $props();

  const copy = getReaderUiCopy();
  let open = $state(false);

  const hiddenCount = $derived(
    stackedTranslations.activeIds.filter((id) => id !== routeTranslationId).length,
  );

  $effect(() => {
    let destroyed = false;
    let cleanup: (() => void) | undefined;

    void import("#lib/hotkeys.svelte.js").then(({ registerHotkey }) => {
      if (destroyed) return;
      const translationsHotkey = registerHotkey("T", (event) => {
        // why: @tanstack/hotkeys fires during IME composition sessions.
        if (event.isComposing) return;
        open = true;
      }, { meta: { name: "Open translations" } });
      cleanup = () => {
        translationsHotkey.unregister();
      };
    });

    return () => {
      destroyed = true;
      cleanup?.();
    };
  });
</script>

<div class="flex-none">
  <TooltipProvider delayDuration={300}>
    <Tooltip>
      <TooltipTrigger>
        {#snippet child({ props })}
          <button
            type="button"
            {...props}
            onclick={() => (open = true)}
            aria-haspopup="dialog"
            aria-expanded={open}
            aria-label={copy.translations.open}
            class="flex size-9 touch-manipulation items-center justify-center gap-2 rounded-control border border-border text-sm font-medium text-foreground transition-colors hover:border-border-strong hover:bg-brand/5 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring sm:w-auto sm:justify-start sm:px-3"
          >
            <svg
              width="17"
              height="17"
              viewBox="0 0 24 24"
              aria-hidden="true"
              class="flex-none"
            >
              <rect width="24" height="24" rx="5.5" fill="var(--brand)" />
              <g fill="none" stroke="var(--on-brand)" stroke-linecap="round" stroke-linejoin="round">
                <path d="M5.9 6.8h7.4" stroke-width="1.5" />
                <path d="M9.6 6.8v4.7" stroke-width="1.5" />
                <path d="m9.6 9.3-3 4.1M9.6 9.3l3 4.1" stroke-width="1.5" />
                <path d="m13.3 17.9 1.9-3.8 1.9 3.8" stroke-width="1.3" />
                <path d="M14 16.6h2.4" stroke-width="1.3" />
                <path d="M12.4 12.5c1-.7 2.3-.9 3.5-.4" stroke-width="1.1" />
                <path d="m15.4 11.3 1 .3-.3 1" stroke-width="1.1" />
                <path d="M18.9 15.4c-.2 1.2-1 2.2-2.1 2.7" stroke-width="1.1" />
                <path d="m16.6 18.4-.9-.4.4-1" stroke-width="1.1" />
              </g>
            </svg>
            <span class="hidden sm:block">{copy.translations.open}</span>
            {#if hiddenCount > 0}
              <span
                data-translation-count
                class="hidden h-5 min-w-5 items-center justify-center rounded-control bg-brand/10 px-1 text-xs font-medium text-brand-ink tabular-nums dark:bg-brand/20 sm:flex"
              >
                {hiddenCount}
              </span>
            {/if}
            <ChevronDownIcon class="hidden size-4 flex-none text-muted-foreground sm:block" />
          </button>
        {/snippet}
      </TooltipTrigger>
      <TooltipContent>{copy.translations.open}</TooltipContent>
    </Tooltip>
  </TooltipProvider>

  <TranslationModal bind:open {onStackChanged} applyChange={changeTypography} />
</div>
