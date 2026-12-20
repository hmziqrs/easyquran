<script lang="ts">
  import TabStrip from "@hmziqrs/brand-svelte/components/tab-strip.svelte";
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
  import SettingsSection from "@hmziqrs/brand-svelte/blocks/app/settings/settings-section.svelte";
  import { onMount } from "svelte";
  import { browser } from "$app/env";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import * as Select from "@hmziqrs/brand-svelte/ui/select";
  import { prefs } from "#lib/stores/prefs.svelte.js";
  import { APPEARANCE_MODES, PALETTES, type AppearanceMode } from "#lib/config/site.js";
  import type { CustomSeeds } from "#lib/theme/derive.js";
  import { cn } from "#lib/utils.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";
  import { SUPPORTED_UI_LOCALES, UI_LOCALES, type UiLocale } from "#lib/i18n/locales.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import SettingSwitch from "./SettingSwitch.svelte";

  let {
    id,
    heading,
    copy,
    locale,
  }: { id: string; heading: string; copy: SettingsCopy["appearance"]; locale: UiLocale } = $props();

  function settingsHrefFor(target: UiLocale): `/${string}` {
    if (target === "en") return `/settings#${id}`;
    return `/${target}/settings#${id}`;
  }

  const languages = SUPPORTED_UI_LOCALES.map((target) => ({
    value: target,
    label: UI_LOCALES[target].endonym,
    direction: UI_LOCALES[target].direction,
  }));

  function onLanguageChange(value: string): void {
    const target = SUPPORTED_UI_LOCALES.find((candidate) => candidate === value);
    if (!target || target === locale) return;
    window.location.assign(publicHref(settingsHrefFor(target)));
  }

  const panel = $derived(copy.panel);
  const appearanceOptions = $derived(
    APPEARANCE_MODES.map((mode) => ({
      value: mode,
      label: panel.appearanceNames[mode],
    })),
  );

  const seeds: { key: keyof CustomSeeds; fallbackVar: string }[] = [
    { key: "bg", fallbackVar: "--background" },
    { key: "accent", fallbackVar: "--primary" },
    { key: "pop", fallbackVar: "--accent" },
  ];

  let copied = $state(false);
  let copyTimer: ReturnType<typeof setTimeout> | null = null;

  function isAppearanceMode(value: string): value is AppearanceMode {
    return APPEARANCE_MODES.some((mode) => mode === value);
  }

  function onAppearanceChange(value: string): void {
    if (isAppearanceMode(value)) {
      prefs.setMode(value);
    }
  }

  function accentSwatch(accent: { light: string; dark: string }): string {
    return prefs.theme === "light" ? accent.light : accent.dark;
  }

  const FALLBACK_HEX = `#${"0".repeat(6)}`;

  function resolveHex(varName: string): string {
    if (!browser) return FALLBACK_HEX;
    const raw = getComputedStyle(document.documentElement).getPropertyValue(varName).trim();
    if (/^#[0-9a-f]{6}$/i.test(raw)) return raw;
    if (!raw) return FALLBACK_HEX;

    const probe = document.createElement("span");
    probe.style.cssText = `position:absolute;visibility:hidden;color:${raw}`;
    document.body.appendChild(probe);
    const rgb = getComputedStyle(probe).color;
    probe.remove();

    const m = /rgba?\((\d+),\s*(\d+),\s*(\d+)/.exec(rgb);
    if (!m) return FALLBACK_HEX;
    return `#${m
      .slice(1, 4)
      .map((n) => Number(n).toString(16).padStart(2, "0"))
      .join("")}`;
  }

  function seedValue(key: keyof CustomSeeds, fallbackVar: string): string {
    return prefs.custom[key] ?? resolveHex(fallbackVar);
  }

  async function copyCss(): Promise<void> {
    try {
      await navigator.clipboard.writeText(prefs.css());
      copied = true;
      if (copyTimer) clearTimeout(copyTimer);
      copyTimer = setTimeout(() => (copied = false), 1600);
    } catch {
      copied = false;
    }
  }

  onMount(() => () => {
    if (copyTimer) clearTimeout(copyTimer);
  });
</script>

<div {id} tabindex="-1" class="scroll-mt-24 outline-none">
  <SettingsSection title={heading} description={copy.intro}>
    <SettingRow label={copy.language} orientation="horizontal">
      <Select.Root type="single" value={locale} onValueChange={onLanguageChange} items={languages}>
        <Select.Trigger aria-label={copy.language} class="min-w-40">
          <span lang={locale} dir={UI_LOCALES[locale].direction}>{UI_LOCALES[locale].endonym}</span>
        </Select.Trigger>
        <Select.Content>
          {#each languages as option (option.value)}
            <Select.Item value={option.value} label={option.label}>
              <span lang={option.value} dir={option.direction}>{option.label}</span>
            </Select.Item>
          {/each}
        </Select.Content>
      </Select.Root>
    </SettingRow>

    <SettingRow label={panel.appearanceLabel} orientation="horizontal">
      <TabStrip
        variant="segmented"
        driver="pressed"
        label={panel.appearanceLabel}
        items={appearanceOptions}
        value={prefs.mode}
        onValueChange={onAppearanceChange}
      />
    </SettingRow>

    <SettingRow
      label={copy.floater}
      description={copy.floaterNote}
      orientation="horizontal"
    >
      <SettingSwitch
        checked={prefs.showTweaksFloater}
        ariaLabel={copy.floater}
        onToggle={() => prefs.setShowTweaksFloater(!prefs.showTweaksFloater)}
      />
    </SettingRow>

    <SettingRow label={panel.paletteLabel} orientation="vertical">
      <div class="grid grid-cols-1 gap-3 pt-1 sm:grid-cols-2" role="group" aria-label={panel.paletteLabel}>
        {#each PALETTES as p (p.id)}
          <button
            type="button"
            title={panel.palettes[p.id].note}
            aria-pressed={prefs.palette === p.id}
            onclick={() => prefs.setPalette(p.id)}
            class={cn(
              "flex items-center gap-3 rounded-card border px-4 py-3 text-start transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
              prefs.palette === p.id
                ? "border-primary bg-primary/10 dark:bg-primary/20"
                : "border-border bg-transparent hover:border-border-strong",
            )}
          >
            <span
              class="size-6 flex-none rounded-control border border-border-strong"
              style={`background:${accentSwatch(p.accentHex)}`}
              aria-hidden="true"
            ></span>
            <span class="min-w-0">
              <span class="block text-sm font-medium text-foreground">
                {panel.palettes[p.id].label}
              </span>
              <span class="block truncate text-xs text-muted-foreground">
                {panel.palettes[p.id].note}
              </span>
            </span>
          </button>
        {/each}
      </div>
    </SettingRow>

    <SettingRow
      label={panel.customColours}
      description={panel.derivedColours}
      orientation="vertical"
    >
      <div class="flex flex-col gap-3 pt-1">
        {#each seeds as s (s.key)}
          <div class="flex items-center gap-3">
            <input
              type="color"
              aria-label={panel.colourInputLabel(panel.seedNames[s.key])}
              value={seedValue(s.key, s.fallbackVar)}
              oninput={(e) => prefs.setCustom(s.key, e.currentTarget.value)}
              class="size-8 flex-none cursor-pointer rounded-control border border-border-strong bg-transparent p-1 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
            />
            <span class="flex-1 text-sm text-foreground">{panel.seedNames[s.key]}</span>
            <span class="text-sm tabular-nums text-muted-foreground">
              {prefs.custom[s.key] ?? panel.preset}
            </span>
            {#if prefs.custom[s.key]}
              <button
                type="button"
                aria-label={panel.resetToPresetLabel(panel.seedNames[s.key])}
                class="rounded-control px-2 py-1 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                onclick={() => prefs.setCustom(s.key, undefined)}
              >
                {panel.clear}
              </button>
            {/if}
          </div>
        {/each}
        {#if prefs.hasCustom}
          <div class="flex justify-end">
            <button
              type="button"
              class="text-xs font-medium text-muted-foreground underline underline-offset-2 transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
              onclick={() => prefs.clearCustom()}
            >
              {panel.clear}
            </button>
          </div>
        {/if}
      </div>
    </SettingRow>

    {#snippet footer()}
      <div class="flex flex-wrap items-center justify-end gap-3">
        <Button variant="outline" size="sm" onclick={copyCss}>
          {copied ? panel.copied : panel.copyCss}
        </Button>
        <Button variant="outline" size="sm" onclick={() => prefs.reset()}>
          {panel.reset}
        </Button>
        <span class="sr-only" aria-live="polite">{copied ? panel.copied : ""}</span>
      </div>
    {/snippet}
  </SettingsSection>
</div>
