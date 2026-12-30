<script lang="ts">
  import { prefs } from "#lib/stores/prefs.svelte.js";
  import type TweaksPanel from "./TweaksPanel.svelte";
  import type { PalettePanelCopy } from "./TweaksPanel.svelte";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { offline } from "#lib/offline/offline-store.svelte.js";
  import { uiDirection, type UiLocale } from "#lib/i18n/locales.js";
  import type { TweaksResolvedCopy } from "#lib/i18n/marketing-copy.js";

  let {
    locale,
    triggerLabel,
    loadCopy,
    showReaderTools = true,
  }: {
    locale: UiLocale;
    triggerLabel: string;
    loadCopy: () => Promise<TweaksResolvedCopy>;
    showReaderTools?: boolean;
  } = $props();

  const direction = $derived(uiDirection(locale));

  let copy = $state<TweaksResolvedCopy>();
  let copyRequest: Promise<void> | undefined;

  let paletteCopy = $state<PalettePanelCopy>();
  let paletteRequest: Promise<void> | undefined;

  let Panel = $state<typeof TweaksPanel>();
  let panelRequest: Promise<void> | undefined;

  function ensureCopy(): void {
    panelRequest ??= import("./TweaksPanel.svelte").then((module) => {
      Panel = module.default;
    });
    copyRequest ??= loadCopy().then((resolved) => {
      copy = resolved;
    });
    paletteRequest ??= (async () => {
      const appearance = await import("#lib/i18n/m/appearance.js");
      const theme = await import("#lib/i18n/m/theme.js");
      const options = { locale } as const;
      paletteCopy = {
        appearanceLabel: appearance.tweaks_appearance(undefined, options),
        paletteLabel: appearance.tweaks_palette(undefined, options),
        systemLabel: theme.theme_system(undefined, options),
        palettes: {
          sacred: {
            label: appearance.tweaks_palette_sacred(undefined, options),
            note: appearance.tweaks_palette_sacred_note(undefined, options),
          },
          ink: {
            label: appearance.tweaks_palette_ink(undefined, options),
            note: appearance.tweaks_palette_ink_note(undefined, options),
          },
          sepia: {
            label: appearance.tweaks_palette_sepia(undefined, options),
            note: appearance.tweaks_palette_sepia_note(undefined, options),
          },
          sapphire: {
            label: appearance.tweaks_palette_sapphire(undefined, options),
            note: appearance.tweaks_palette_sapphire_note(undefined, options),
          },
        },
      };
    })();
  }

  async function toggle(): Promise<void> {
    if (open) {
      open = false;
      return;
    }
    ensureCopy();
    await copyRequest;
    await paletteRequest;
    await panelRequest;
    open = true;
  }

  let open = $state(false);
  let triggerButton = $state<HTMLButtonElement>();
  let firstControl = $state<HTMLButtonElement>();
  let panelEl = $state<HTMLDivElement>();

  function onKeydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === "Escape" && open) {
      open = false;
      triggerButton?.focus();
    }
  }

  function onPointerDown(event: PointerEvent) {
    if (!open) return;
    const target = event.target as Node | null;
    if (!target) return;
    if (panelEl?.contains(target)) return;
    if (triggerButton?.contains(target)) return;
    open = false;
  }

  $effect(() => {
    if (open && firstControl) {
      firstControl.focus();
    }
  });

  $effect(() => {
    if (
      showReaderTools &&
      (offline.status === "downloading" || offline.status === "staging")
    ) {
      ensureCopy();
    }
  });
</script>

<svelte:window onkeydown={onKeydown} onpointerdown={onPointerDown} />

{#if prefs.showTweaksFloater}
<div
  lang={locale}
  dir={direction}
  data-tweaks-root
  class="fixed end-5 bottom-5 z-[1000] hidden flex-col items-end gap-3 md:flex"
>
  <TooltipProvider delayDuration={400}>
  {#if open && copy && paletteCopy && Panel}
    <Panel
      {copy}
      {paletteCopy}
      {showReaderTools}
      onClose={() => (open = false)}
      bind:panelEl
      bind:firstControl
    />
  {/if}

  <Tooltip>
    <TooltipTrigger>
      {#snippet child({ props })}
        <button
          {...props}
          type="button"
          bind:this={triggerButton}
          onclick={toggle}
          aria-label={triggerLabel}
          aria-expanded={open}
          aria-controls="tweaks-panel"
          class="flex size-9 items-center justify-center rounded-control border border-border-strong bg-popover/95 text-foreground-secondary shadow-raised backdrop-blur-md transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          {#if open}<span class="text-sm">✕</span>{:else}<span class="text-lg leading-none">◐</span>{/if}
        </button>
      {/snippet}
    </TooltipTrigger>
    <TooltipContent class="z-[1010]">{triggerLabel}</TooltipContent>
  </Tooltip>
  </TooltipProvider>
</div>
{/if}
