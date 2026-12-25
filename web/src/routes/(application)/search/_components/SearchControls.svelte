<script lang="ts">
  import { Icon } from "#lib/components/icon/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import type { SearchCopy } from "#lib/i18n/search-copy.js";
  import VoiceSearchButton from "#lib/components/search/VoiceSearchButton.svelte";

  let {
    copy,
    query,
    searching,
    selected,
    pickerOpen,
    onQuery,
    onRemove,
    onTogglePicker,
  }: {
    copy: SearchCopy;
    query: string;
    searching: boolean;
    selected: { id: string; name: string }[];
    pickerOpen: boolean;
    onQuery: (value: string) => void;
    onRemove: (id: string) => void;
    onTogglePicker: () => void;
  } = $props();
</script>

<div class="flex flex-col gap-4">
  <div>
    <label for="search-query" class="sr-only">{copy.inputLabel}</label>
    <div class="relative flex items-center">
      <Icon
        name="search"
        size={18}
        class="pointer-events-none absolute start-4 text-muted-foreground"
      />
      <input
        id="search-query"
        type="search"
        value={query}
        oninput={(event) => onQuery(event.currentTarget.value)}
        placeholder={copy.placeholder}
        aria-busy={searching}
        autocomplete="off"
        spellcheck="false"
        class="h-12 w-full rounded-control border border-border bg-background ps-12 pe-4 text-base text-foreground outline-none transition-colors placeholder:text-muted-foreground focus:border-border-strong focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
      />
    </div>
    <div class="mt-3">
      <VoiceSearchButton onTranscript={onQuery} />
    </div>
  </div>

  <TooltipProvider delayDuration={300}>
  <div class="flex flex-wrap items-center gap-2">
    <button
      type="button"
      onclick={onTogglePicker}
      aria-expanded={pickerOpen}
      class="inline-flex h-11 items-center gap-2 rounded-control border border-border px-4 md:h-9 text-sm font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground"
    >
      {copy.filterOpen}
      {#if selected.length > 0}
        <span class="text-muted-foreground">·</span>
        <span class="text-muted-foreground">{copy.filterSelected(selected.length)}</span>
      {/if}
    </button>

    {#each selected as chip (chip.id)}
      <span
        class="inline-flex h-11 max-w-full items-center gap-2 rounded-control border border-transparent bg-primary ps-3 pe-1 md:h-9 md:pe-3 text-xs font-medium text-primary-foreground"
      >
        <span class="min-w-0 max-w-48 truncate">{chip.name}</span>
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <button
                {...props}
                type="button"
                onclick={() => onRemove(chip.id)}
                aria-label={`${chip.name} ×`}
                class="flex size-11 flex-none cursor-pointer items-center justify-center rounded-control-inner opacity-80 md:size-auto md:p-1 transition-opacity hover:opacity-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary-foreground"
              >
                ×
              </button>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent>{chip.name} ×</TooltipContent>
        </Tooltip>
      </span>
    {/each}
  </div>
  </TooltipProvider>
</div>
