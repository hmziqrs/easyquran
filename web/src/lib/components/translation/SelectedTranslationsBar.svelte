<script lang="ts">
  import ArrowDownIcon from "@lucide/svelte/icons/arrow-down";
  import ArrowUpIcon from "@lucide/svelte/icons/arrow-up";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import SlidersHorizontalIcon from "@lucide/svelte/icons/sliders-horizontal";
  import { STACKED_MAX_EXTRAS, type TranslationCatalogueEntry } from "#lib/data/quran-types.js";
  import { flagFor } from "#lib/quran/catalogue.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import type { ReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { reader_lanes_settings_title } from "#lib/i18n/m/reader.js";
  import { Icon } from "#lib/components/icon/index.js";
  import { Tooltip, TooltipContent, TooltipTrigger } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { cn } from "#lib/utils.js";
  import { scriptFontClass } from "./translation-modal-helpers";

  let {
    picking,
    quickRows,
    currentPick,
    selectedRows,
    selectedIds,
    copy,
    settingsOpen = $bindable(false),
    onPick,
    onToggleEnabled,
    onReorder,
    onRemove,
    onClear,
  }: {
    picking: boolean;
    quickRows: readonly TranslationCatalogueEntry[];
    currentPick: string | null | undefined;
    selectedRows: readonly TranslationCatalogueEntry[];
    selectedIds: readonly string[];
    copy: ReaderUiCopy;
    settingsOpen?: boolean;
    onPick: (id: string) => void;
    onToggleEnabled: () => void;
    onReorder: (id: string, delta: -1 | 1) => void;
    onRemove: (id: string) => void;
    onClear: () => void;
  } = $props();

  const laneSettingsLabel = $derived(reader_lanes_settings_title(undefined, { locale: copy.locale }));
</script>

{#if picking}
  {#if quickRows.length > 0}
    <div data-quick-picks class="flex items-center gap-3">
      <span class="flex-none text-xs font-medium text-muted-foreground">
        {copy.shell.readingRecent}
      </span>
      <div
        class="flex min-w-0 flex-1 touch-manipulation items-center gap-2 overflow-x-auto overscroll-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        {#each quickRows as entry (entry.id)}
          {const current = $derived(entry.id === currentPick)}
          <button
            type="button"
            data-quick-pick={entry.id}
            aria-pressed={current}
            onclick={() => onPick(entry.id)}
            class={cn(
              "inline-flex h-11 max-w-full flex-none cursor-pointer touch-manipulation items-center gap-2 rounded-control border px-3 md:h-9 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
              current
                ? "border-brand bg-brand/10 text-brand-ink dark:bg-brand/20"
                : "border-border bg-transparent text-foreground hover:border-border-strong",
            )}
          >
            <span class="flex-none text-xs leading-none" aria-hidden="true">
              {flagFor(entry.languageCode).flag}
            </span>
            <span class={cn("min-w-0 truncate", scriptFontClass(entry.languageCode))} dir="auto">
              {entry.name}
            </span>
          </button>
        {/each}
      </div>
    </div>
  {/if}
{:else if selectedRows.length > 0}
  <div data-selected-chips class="flex flex-wrap items-center justify-between gap-2">
    <div
      data-selected-list
      class="flex max-h-32 w-full min-w-0 touch-manipulation flex-col gap-1 overflow-y-auto overscroll-contain md:max-h-none md:w-auto md:flex-1 md:flex-row md:items-center md:gap-2 md:overflow-x-auto md:overflow-y-hidden md:[scrollbar-width:none] md:[&::-webkit-scrollbar]:hidden"
    >
      {#each selectedRows as entry (entry.id)}
        {const extraIndex = $derived(selectedIds.indexOf(entry.id))}
        <div
          data-chip={entry.id}
          class="group/chip flex h-11 w-full flex-none touch-manipulation items-center md:inline-flex md:h-9 md:w-auto md:max-w-full gap-1 rounded-control border border-border bg-transparent ps-3 pe-1 transition-colors hover:border-border-strong"
        >
          <span class="flex-none text-xs leading-none" aria-hidden="true">
            {flagFor(entry.languageCode).flag}
          </span>
          <span
            class={cn(
              "min-w-0 flex-1 truncate text-xs font-medium text-foreground md:flex-initial",
              scriptFontClass(entry.languageCode),
            )}
          >
            <bdi>{entry.name}</bdi>
          </span>
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  onclick={() => onReorder(entry.id, -1)}
                  disabled={extraIndex <= 0}
                  aria-label={copy.stacked.moveUp}
                  class="relative flex size-11 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control-inner text-muted-foreground transition-colors md:size-7 md:before:absolute md:before:-inset-y-1 md:before:inset-x-0 md:before:content-[''] hover:bg-foreground/[0.04] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:cursor-not-allowed disabled:opacity-30"
                >
                  <ArrowUpIcon size={12} />
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{copy.stacked.moveUp}</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  onclick={() => onReorder(entry.id, 1)}
                  disabled={extraIndex === -1 || extraIndex >= selectedIds.length - 1}
                  aria-label={copy.stacked.moveDown}
                  class="relative flex size-11 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control-inner text-muted-foreground transition-colors md:size-7 md:before:absolute md:before:-inset-y-1 md:before:inset-x-0 md:before:content-[''] hover:bg-foreground/[0.04] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:cursor-not-allowed disabled:opacity-30"
                >
                  <ArrowDownIcon size={12} />
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{copy.stacked.moveDown}</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  onclick={() => onRemove(entry.id)}
                  aria-label={copy.stacked.remove}
                  class="relative flex size-11 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control-inner text-muted-foreground transition-colors md:size-7 md:before:absolute md:before:-inset-y-1 md:before:inset-x-0 md:before:content-[''] hover:bg-foreground/[0.04] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                >
                  <Icon name="x" size={13} />
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{copy.stacked.remove}</TooltipContent>
          </Tooltip>
        </div>
      {/each}
    </div>
    <div data-stack-toggle class="flex w-full touch-manipulation flex-wrap items-center gap-2 text-xs text-muted-foreground md:w-auto md:flex-none md:flex-nowrap">
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <span {...props} class="tabular-nums">
              {copy.stacked.count(selectedIds.length, STACKED_MAX_EXTRAS)}
            </span>
          {/snippet}
        </TooltipTrigger>
        <TooltipContent>{copy.translations.capNote(STACKED_MAX_EXTRAS)}</TooltipContent>
      </Tooltip>
      <button
        type="button"
        onclick={onClear}
        class="relative inline-flex h-11 cursor-pointer touch-manipulation items-center rounded-control px-2 transition-colors before:absolute before:-inset-1 before:content-[''] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:h-9"
      >
        {copy.stacked.clear}
      </button>
      <button
        type="button"
        data-lane-settings-toggle
        aria-expanded={settingsOpen}
        onclick={() => (settingsOpen = !settingsOpen)}
        class={cn(
          "inline-flex h-11 flex-none cursor-pointer touch-manipulation items-center gap-2 rounded-control border px-3 md:h-9 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
          settingsOpen
            ? "border-brand bg-brand/10 text-brand-ink dark:bg-brand/20"
            : "border-border bg-transparent text-foreground-secondary hover:border-border-strong hover:text-foreground",
        )}
      >
        <SlidersHorizontalIcon size={14} aria-hidden="true" />
        <span>{laneSettingsLabel}</span>
        <ChevronDownIcon
          size={14}
          class={cn("transition-transform", settingsOpen && "rotate-180")}
          aria-hidden="true"
        />
      </button>
      <button
        type="button"
        data-show-toggle
        aria-pressed={stackedTranslations.enabled}
        onclick={onToggleEnabled}
        class={cn(
          "ms-auto flex h-11 min-w-11 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control border px-3 md:ms-0 md:h-9 md:min-w-0 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
          stackedTranslations.enabled
            ? "border-brand bg-brand/10 text-brand-ink dark:bg-brand/20"
            : "border-border bg-transparent text-foreground-secondary hover:border-border-strong hover:text-foreground",
        )}
      >
        {stackedTranslations.enabled ? copy.stacked.on : copy.stacked.off}
      </button>
    </div>
  </div>
{/if}
