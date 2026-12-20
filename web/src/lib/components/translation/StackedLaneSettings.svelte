<script lang="ts">
  import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
  import {
    LANE_STEP_MAX,
    LANE_STEP_MIN,
    stackedTranslations,
    type LaneLayout,
  } from "#lib/stores/stacked-translations.svelte.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import {
    reader_lanes_layout_label,
    reader_lanes_layout_parallel,
    reader_lanes_layout_stacked,
    reader_lanes_settings_title,
    reader_lanes_text_larger,
    reader_lanes_text_reset,
    reader_lanes_text_smaller,
  } from "#lib/i18n/m/reader.js";
  import { Tooltip, TooltipContent, TooltipTrigger } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { cn } from "#lib/utils.js";
  import { scriptFontClass } from "./translation-modal-helpers";

  const msg = { locale: appLocale() };
  const LAYOUTS: readonly LaneLayout[] = ["stacked", "parallel"];

  function layoutLabel(layout: LaneLayout): string {
    if (layout === "parallel") return reader_lanes_layout_parallel(undefined, msg);
    return reader_lanes_layout_stacked(undefined, msg);
  }

  type LaneMeta = { name: string; fontClass: string };

  function laneMeta(id: string): LaneMeta {
    const entry = TRANSLATION_CATALOGUE_BY_ID.get(id);
    if (entry === undefined) return { name: id, fontClass: "" };
    return { name: entry.name, fontClass: scriptFontClass(entry.languageCode) };
  }
</script>

<section data-lane-settings class="flex flex-col gap-3">
  <h3 class="text-xs font-medium text-muted-foreground">
    {reader_lanes_settings_title(undefined, msg)}
  </h3>

  <div class="flex items-center justify-between gap-3">
    <span id="lane-layout-label" class="text-sm font-medium text-foreground">
      {reader_lanes_layout_label(undefined, msg)}
    </span>
    <div
      role="group"
      aria-labelledby="lane-layout-label"
      class="flex h-9 flex-none items-center gap-1 rounded-control border border-border p-1"
    >
      {#each LAYOUTS as layout (layout)}
        {const active = $derived(stackedTranslations.layout === layout)}
        <button
          type="button"
          data-layout={layout}
          aria-pressed={active}
          onclick={() => stackedTranslations.setLayout(layout)}
          class={cn(
            "h-full cursor-pointer touch-manipulation rounded-control-inner px-3 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
            active
              ? "bg-brand/10 text-brand-ink dark:bg-brand/20"
              : "text-foreground-secondary hover:text-foreground",
          )}
        >
          {layoutLabel(layout)}
        </button>
      {/each}
    </div>
  </div>

  <ul class="flex flex-col gap-2">
    {#each stackedTranslations.ids as id (id)}
      {const step = $derived(stackedTranslations.laneStep(id))}
      {const meta = $derived(laneMeta(id))}
      {const smallerLabel = $derived(reader_lanes_text_smaller({ name: meta.name }, msg))}
      {const resetLabel = $derived(reader_lanes_text_reset({ name: meta.name }, msg))}
      {const largerLabel = $derived(reader_lanes_text_larger({ name: meta.name }, msg))}
      <li data-lane-size={id} class="flex items-center justify-between gap-3">
        <span class={cn("min-w-0 truncate text-sm text-foreground", meta.fontClass)}>
          <bdi>{meta.name}</bdi>
        </span>
        <div class="flex h-9 flex-none items-center gap-1 rounded-control border border-border p-1">
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  data-lane-smaller
                  aria-label={smallerLabel}
                  disabled={step <= LANE_STEP_MIN}
                  onclick={() => stackedTranslations.stepLane(id, -1)}
                  class="h-full w-8 cursor-pointer touch-manipulation rounded-control-inner text-xs font-medium text-foreground transition-colors hover:bg-foreground/[0.04] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:cursor-not-allowed disabled:opacity-40"
                >
                  A&minus;
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{smallerLabel}</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  data-lane-reset
                  aria-label={resetLabel}
                  disabled={step === 0}
                  onclick={() => stackedTranslations.resetLane(id)}
                  class="h-full cursor-pointer touch-manipulation rounded-control-inner px-2 text-xs font-medium text-foreground-secondary transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:cursor-not-allowed disabled:opacity-40"
                >
                  A
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{resetLabel}</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  data-lane-larger
                  aria-label={largerLabel}
                  disabled={step >= LANE_STEP_MAX}
                  onclick={() => stackedTranslations.stepLane(id, 1)}
                  class="h-full w-8 cursor-pointer touch-manipulation rounded-control-inner text-xs font-medium text-foreground transition-colors hover:bg-foreground/[0.04] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:cursor-not-allowed disabled:opacity-40"
                >
                  A+
                </button>
              {/snippet}
            </TooltipTrigger>
            <TooltipContent>{largerLabel}</TooltipContent>
          </Tooltip>
        </div>
      </li>
    {/each}
  </ul>
</section>
