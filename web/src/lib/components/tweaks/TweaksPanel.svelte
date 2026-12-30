<script lang="ts" module>
  import type { PaletteId } from "#lib/config/site.js";

  export interface PalettePanelCopy {
    appearanceLabel: string;
    paletteLabel: string;
    systemLabel: string;
    palettes: Record<PaletteId, { label: string; note: string }>;
  }
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { browser } from "$app/env";
  import { prefs } from "#lib/stores/prefs.svelte.js";
  import { APPEARANCE_MODES, PALETTES } from "#lib/config/site.js";
  import type { CustomSeeds } from "#lib/theme/derive.js";
  import Notifications from "#lib/components/notifications/Notifications.svelte";
  import OfflinePack from "#lib/components/status/OfflinePack.svelte";
  import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { cn } from "#lib/utils.js";
  import type { TweaksResolvedCopy } from "#lib/i18n/marketing-copy.js";

  let {
    copy,
    paletteCopy,
    showReaderTools,
    onClose,
    panelEl = $bindable(),
    firstControl = $bindable(),
  }: {
    copy: TweaksResolvedCopy;
    paletteCopy: PalettePanelCopy;
    showReaderTools: boolean;
    onClose: () => void;
    panelEl?: HTMLDivElement;
    firstControl?: HTMLButtonElement;
  } = $props();

  const closeLabel = $derived(copy.closePanel);
  let copied = $state(false);
  let copyTimer: ReturnType<typeof setTimeout> | null = null;

  function modeLabel(mode: string): string {
    if (mode === "system") return paletteCopy.systemLabel;
    if (mode === "dark") return copy.themeNames.dark;
    return copy.themeNames.light;
  }

  const seeds: { key: keyof CustomSeeds; fallbackVar: string }[] = [
    { key: "bg", fallbackVar: "--background" },
    { key: "accent", fallbackVar: "--primary" },
    { key: "pop", fallbackVar: "--accent" },
  ];

  const pill = "rounded-control border px-3 py-1 text-caption transition-colors duration-150";
  const on = "border-primary bg-primary-soft text-foreground";
  const off = "border-border-strong text-foreground-secondary hover:text-foreground";

  function pillClass(active: boolean): string {
    return cn(pill, active ? on : off);
  }

  function accentSwatch(accent: { light: string; dark: string }): string {
    return prefs.theme === "light" ? accent.light : accent.dark;
  }

  function resolveHex(varName: string): string {
    if (!browser) return "";
    const raw = getComputedStyle(document.documentElement).getPropertyValue(varName).trim();
    if (/^#[0-9a-f]{6}$/i.test(raw)) return raw;
    if (!raw) return "";

    const probe = document.createElement("span");
    probe.style.cssText = `position:absolute;visibility:hidden;color:${raw}`;
    document.body.appendChild(probe);
    const rgb = getComputedStyle(probe).color;
    probe.remove();

    const m = /rgba?\((\d+),\s*(\d+),\s*(\d+)/.exec(rgb);
    if (!m) return "";
    return `#${m
      .slice(1, 4)
      .map((n) => Number(n).toString(16).padStart(2, "0"))
      .join("")}`;
  }

  function seedValue(key: keyof CustomSeeds, fallbackVar: string): string {
    return prefs.custom[key] ?? resolveHex(fallbackVar);
  }

  async function copyCss() {
    try {
      await navigator.clipboard.writeText(prefs.css());
      copied = true;
      if (copyTimer) clearTimeout(copyTimer);
      copyTimer = setTimeout(() => (copied = false), 1600);
    } catch {
    }
  }

  onMount(() => () => {
    if (copyTimer) clearTimeout(copyTimer);
  });
</script>

<div
  id="tweaks-panel"
  bind:this={panelEl}
  role="dialog"
  aria-modal="false"
  aria-label={copy.settings}
  class="flex max-h-[min(80vh,640px)] w-[288px] flex-col overflow-hidden rounded-card border border-border-strong bg-popover/95 shadow-raised backdrop-blur-md"
>
  <div class="overflow-y-auto overflow-x-hidden p-4">
  <div class="mb-3 flex items-center justify-between gap-2">
    <span class="eyebrow">{copy.settings}</span>
    <Tooltip>
      <TooltipTrigger>
        {#snippet child({ props })}
          <button
            {...props}
            type="button"
            class="inline-flex size-9 items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
            onclick={onClose}
            bind:this={firstControl}
            aria-label={closeLabel}>✕</button
          >
        {/snippet}
      </TooltipTrigger>
      <TooltipContent class="z-[1010]">{closeLabel}</TooltipContent>
    </Tooltip>
  </div>

  <div class="grid grid-cols-1 gap-4">
    <div>
      <div class="mb-2 text-caption text-muted-foreground">{paletteCopy.appearanceLabel}</div>
      <div class="flex gap-2">
        {#each APPEARANCE_MODES as m (m)}
          <button
            type="button"
            class={pillClass(prefs.mode === m)}
            aria-pressed={prefs.mode === m}
            onclick={() => prefs.setMode(m)}>{modeLabel(m)}</button
          >
        {/each}
      </div>
    </div>

    <div>
      <div class="mb-2 text-caption text-muted-foreground">{paletteCopy.paletteLabel}</div>
      <div class="flex flex-col gap-1">
        {#each PALETTES as p (p.id)}
          <button
            type="button"
            title={paletteCopy.palettes[p.id].note}
            aria-pressed={prefs.palette === p.id}
            onclick={() => prefs.setPalette(p.id)}
            class={cn(
              "flex items-center gap-3 rounded-control border px-2 py-2 text-start transition-colors",
              prefs.palette === p.id
                ? "border-primary bg-primary-soft"
                : "border-border hover:border-border-strong",
            )}
          >
            <span
              class="size-5 flex-none rounded-none border border-border-strong"
              style={`background:${accentSwatch(p.accentHex)}`}
            ></span>
            <span class="min-w-0">
              <span class="block text-caption text-foreground">{paletteCopy.palettes[p.id].label}</span>
              <span class="block truncate text-micro text-muted-foreground"
                >{paletteCopy.palettes[p.id].note}</span
              >
            </span>
          </button>
        {/each}
      </div>
    </div>

    <div>
      <div class="mb-2 flex items-center justify-between">
        <span class="text-caption text-muted-foreground">{copy.customColours}</span>
        {#if prefs.hasCustom}
          <button
            type="button"
            class="text-micro text-muted-foreground underline underline-offset-2 transition-colors hover:text-foreground"
            onclick={() => prefs.clearCustom()}>{copy.clear}</button
          >
        {/if}
      </div>
      <div class="flex flex-col gap-2">
        {#each seeds as s (s.key)}
          <div class="flex items-center gap-2">
            <input
              type="color"
              aria-label={copy.colourInputLabel(copy.seedNames[s.key])}
              value={seedValue(s.key, s.fallbackVar)}
              oninput={(e) => prefs.setCustom(s.key, e.currentTarget.value)}
              class="size-7 flex-none cursor-pointer rounded-control border border-border-strong bg-transparent p-1"
            />
            <span class="flex-1 text-caption text-foreground-secondary">{copy.seedNames[s.key]}</span>
            <span class="font-mono text-micro text-muted-foreground">
              {prefs.custom[s.key] ?? copy.preset}
            </span>
            {#if prefs.custom[s.key]}
              {const resetLabel = $derived(copy.resetToPresetLabel(copy.seedNames[s.key]))}
              <Tooltip>
                <TooltipTrigger>
                  {#snippet child({ props })}
                    <button
                      {...props}
                      type="button"
                      aria-label={resetLabel}
                      class="inline-flex size-7 items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                      onclick={() => prefs.setCustom(s.key, undefined)}>✕</button
                    >
                  {/snippet}
                </TooltipTrigger>
                <TooltipContent class="z-[1010]">{resetLabel}</TooltipContent>
              </Tooltip>
            {/if}
          </div>
        {/each}
      </div>
      <p class="mt-2 text-micro text-muted-foreground">
        {copy.derivedColours}
      </p>
    </div>

    <div class="flex gap-2">
      <button type="button" class={cn(pill, off, "flex-1")} onclick={copyCss}>
        {copied ? copy.copied : copy.copyCss}
      </button>
      <button type="button" class={cn(pill, off, "flex-1")} onclick={() => prefs.reset()}>
        {copy.reset}
      </button>
    </div>

    {#if showReaderTools}
      <hr class="border-border" />
      {#if copy.notifications}
        <Notifications copy={copy.notifications} />
      {/if}
      <hr class="border-border" />
      {#if copy.offlinePack}
        <OfflinePack copy={copy.offlinePack} />
      {/if}
    {/if}
  </div>
  </div>
</div>
