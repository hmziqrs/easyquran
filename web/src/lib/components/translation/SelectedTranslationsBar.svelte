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
  import { Tooltip, TooltipContent, TooltipTrigger } from "#lib/components/ui/tooltip/index.js";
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
          {@const current = entry.id === currentPick}
          <button
            type="button"
            data-quick-pick={entry.id}
            aria-pressed={current}
            onclick={() => onPick(entry.id)}
            class={cn(
              "inline-flex h-11 max-w-full flex-none cursor-pointer touch-manipulation items-center gap-2 rounded-control border px-3 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:h-8",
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
  <div data-stack-toggle class="flex items-center justify-between gap-3">
    <span class="text-sm font-medium text-foreground">{copy.stacked.show}</span>
    <div class="flex items-center gap-2">
      <button
        type="button"
        data-lane-settings-toggle
        aria-expanded={settingsOpen}
        onclick={() => (settingsOpen = !settingsOpen)}
        class={cn(
          "inline-flex h-9 flex-none cursor-pointer touch-manipulation items-center gap-2 rounded-control border px-3 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:h-8",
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
          "flex h-9 flex-none cursor-pointer touch-manipulation items-center rounded-pill border px-3 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:h-8",
          stackedTranslations.enabled
            ? "border-brand bg-brand/10 text-brand-ink dark:bg-brand/20"
            : "border-border bg-transparent text-foreground-secondary hover:border-border-strong hover:text-foreground",
        )}
      >
        {stackedTranslations.enabled ? copy.stacked.on : copy.stacked.off}
      </button>
    </div>
  </div>

  <div data-selected-chips class="flex items-center justify-between gap-3">
    <div
      class="flex min-w-0 flex-1 touch-manipulation items-center gap-2 overflow-x-auto overscroll-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
    >
      {#each selectedRows as entry (entry.id)}
        {@const extraIndex = selectedIds.indexOf(entry.id)}
        <div
          data-chip={entry.id}
          class="group/chip inline-flex h-11 max-w-full flex-none touch-manipulation items-center gap-1 rounded-pill border border-border bg-transparent ps-3 pe-1 transition-colors hover:border-border-strong md:h-8"
        >
          <span class="flex-none text-xs leading-none" aria-hidden="true">
            {flagFor(entry.languageCode).flag}
          </span>
          <span
            class={cn(
              "min-w-0 truncate text-xs font-medium text-foreground",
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
                  class="relative flex h-11 w-8 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control text-muted-foreground opacity-0 transition-[width,opacity] before:absolute before:-inset-x-2 before:inset-y-0 before:content-[''] hover:text-foreground focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring group-hover/chip:opacity-100 group-focus-within/chip:opacity-100 md:h-8 [@media(hover:hover)]:w-0 [@media(hover:hover)]:overflow-hidden [@media(hover:hover)]:group-hover/chip:w-8 [@media(hover:hover)]:group-focus-within/chip:w-8 [@media(hover:hover)]:focus-visible:w-8 [@media(hover:none)]:enabled:opacity-100 disabled:cursor-not-allowed disabled:opacity-30"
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
                  class="relative flex h-11 w-8 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control text-muted-foreground opacity-0 transition-[width,opacity] before:absolute before:-inset-x-2 before:inset-y-0 before:content-[''] hover:text-foreground focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring group-hover/chip:opacity-100 group-focus-within/chip:opacity-100 md:h-8 [@media(hover:hover)]:w-0 [@media(hover:hover)]:overflow-hidden [@media(hover:hover)]:group-hover/chip:w-8 [@media(hover:hover)]:group-focus-within/chip:w-8 [@media(hover:hover)]:focus-visible:w-8 [@media(hover:none)]:enabled:opacity-100 disabled:cursor-not-allowed disabled:opacity-30"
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
                  class="relative flex h-11 w-8 flex-none cursor-pointer touch-manipulation items-center justify-center rounded-control text-muted-foreground transition-colors before:absolute before:-inset-x-2 before:inset-y-0 before:content-[''] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring md:h-8"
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
    <div class="flex flex-none touch-manipulation items-center gap-3 text-xs text-muted-foreground">
      <span class="tabular-nums" title={copy.translations.capNote(STACKED_MAX_EXTRAS)}>
        {copy.stacked.count(selectedIds.length, STACKED_MAX_EXTRAS)}
      </span>
      <button
        type="button"
        onclick={onClear}
        class="relative cursor-pointer touch-manipulation rounded-control py-2.5 transition-colors before:absolute before:-inset-2 before:content-[''] hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
      >
        {copy.stacked.clear}
      </button>
    </div>
  </div>
{/if}
