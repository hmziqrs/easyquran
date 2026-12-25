<script lang="ts">
  import { Command, Dialog, mergeProps } from "bits-ui";
  import { Kbd } from "@hmziqrs/brand-svelte/ui/kbd";
  import { Spinner } from "@hmziqrs/brand-svelte/ui/spinner";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { Icon } from "#lib/components/icon/index.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import { nav_close_panel } from "#lib/i18n/m/chrome.js";
  import { palette_placeholder } from "#lib/i18n/m/palette.js";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import { createVoiceSearch } from "./voice-search.svelte";

  let {
    ref = $bindable(null),
    value = $bindable(""),
    searching,
    listId,
  }: {
    ref?: HTMLInputElement | null;
    value?: string;
    searching: boolean;
    listId: string;
  } = $props();

  const options = { locale: getLocale() as UiLocale } as const;
  const closeLabel = nav_close_panel(undefined, options);
  const placeholder = palette_placeholder(undefined, options);

  const voice = createVoiceSearch((text) => {
    value = text;
    ref?.focus();
  });

  function keepFromResults(event: KeyboardEvent): void {
    if (event.key === "Enter") event.stopPropagation();
  }

  const button =
    "inline-flex size-9 flex-none items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-foreground/8 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
</script>

<div class="flex h-14 flex-none items-center gap-3 border-b border-border ps-4 pe-2 sm:h-16 sm:ps-6 sm:pe-4">
  <span class="flex size-5 flex-none items-center justify-center text-muted-foreground">
    {#if searching}
      <Spinner class="size-5" />
    {:else}
      <Icon name="search" size={20} />
    {/if}
  </span>
  <Command.Input
    bind:ref
    bind:value
    {placeholder}
    aria-controls={listId}
    aria-label="Search the Quran and the site"
    class="h-full min-w-0 flex-1 border-0 bg-transparent p-0 text-base text-foreground ring-0 outline-none placeholder:text-muted-foreground focus:ring-0 focus:outline-none sm:text-lg"
  />
  <div class="flex flex-none items-center gap-1">
    <TooltipProvider delayDuration={300}>
      {#if voice.supported}
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <button
                {...mergeProps(props, { onclick: voice.toggle, onkeydown: keepFromResults })}
                type="button"
                aria-label={voice.label}
                class={[button, voice.listening && "bg-primary/15 text-brand-ink"]}
              >
                <Icon name="mic" size={18} />
              </button>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent side="bottom" class="max-w-72">
            <span class="flex flex-col gap-1">
              <span class="font-medium">{voice.label}</span>
              <span>{voice.privacy}</span>
            </span>
          </TooltipContent>
        </Tooltip>
      {/if}
      <Tooltip>
        <TooltipTrigger>
          {#snippet child({ props })}
            <Dialog.Close
              {...mergeProps(props, { onkeydown: keepFromResults })}
              aria-label={closeLabel}
              class={[button, "sm:w-auto sm:px-2"]}
            >
              <Icon name="x" size={18} class="sm:hidden" />
              <Kbd class="hidden sm:inline-flex">esc</Kbd>
            </Dialog.Close>
          {/snippet}
        </TooltipTrigger>
        <TooltipContent side="bottom">{closeLabel}</TooltipContent>
      </Tooltip>
    </TooltipProvider>
  </div>
</div>

<div role="status" aria-live="polite" class="flex-none">
  {#if voice.message}
    <div class="flex flex-col gap-1 border-b border-border px-4 py-3 text-xs sm:px-6">
      <p class="font-medium text-foreground">{voice.message}</p>
      <p class="text-muted-foreground">{voice.privacy}</p>
    </div>
  {/if}
</div>
