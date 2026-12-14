<script lang="ts">
  import { layerTotal, layoutUsageSegments, type StorageLayer } from "#lib/stores/storage-report.svelte.js";
  import { formatBytes } from "#lib/utils.js";

  const TRACK_UNITS = 400;
  const TRACK_HEIGHT = 12;

  // why: usage-bar-guard.test.ts enforces bare var(--token) fills on LAYER_FILL so every palette stays consistent.
  const LAYER_FILL = {
    arabic: "var(--primary)",
    translations: "var(--primary-soft)",
    pack: "var(--primary-hover)",
    pages: "var(--bg-3)",
    data: "var(--fg-4)",
    other: "var(--fg-4)",
  } satisfies Record<StorageLayer["id"], string>;

  let {
    layers,
    labels,
    usageBytes,
    usedLabel,
  }: {
    layers: readonly StorageLayer[];
    labels: Readonly<Record<StorageLayer["id"], string>>;
    usageBytes: number | null;
    usedLabel: string;
  } = $props();

  const trackBytes = $derived(usageBytes !== null && usageBytes > 0 ? usageBytes : layerTotal(layers));
  const widths = $derived(
    layoutUsageSegments(
      TRACK_UNITS,
      layers,
      trackBytes,
    ),
  );
  const segments = $derived.by(() => {
    let acc = 0;
    return layers.map((layer, i) => {
      const width = widths[i] ?? 0;
      const segment = { layer, width, offset: acc };
      acc += width;
      return segment;
    });
  });
  const composedTitle = $derived(usedLabel);
  const hasBar = $derived(trackBytes > 0);
  const legendLayers = $derived(layers.filter((layer) => layer.bytes > 0));

  function percent(bytes: number): string {
    if (trackBytes <= 0) return "—";
    return `${Math.round((bytes / trackBytes) * 100)}%`;
  }

  function segmentTitle(layer: StorageLayer): string {
    return `${labels[layer.id]} · ${formatBytes(layer.bytes)} · ${percent(layer.bytes)}`;
  }
</script>

{#if hasBar}
  <svg
    viewBox="0 0 {TRACK_UNITS} {TRACK_HEIGHT}"
    preserveAspectRatio="none"
    role="img"
    aria-label={composedTitle}
    class="block h-3 w-full overflow-hidden rounded-pill border border-border bg-transparent"
  >
    <title>{composedTitle}</title>
    <defs>
      <pattern
        id="usage-other-stripes"
        width="6"
        height="6"
        patternUnits="userSpaceOnUse"
        patternTransform="rotate(45)"
      >
        <rect width="6" height="6" fill="var(--bg-2)"></rect>
        <rect width="3" height="6" fill="var(--fg-4)"></rect>
      </pattern>
    </defs>
    {#each segments as segment (segment.layer.id)}
      {#if segment.width > 0}
        <rect
          x={segment.offset}
          y="0"
          width={segment.width}
          height={TRACK_HEIGHT}
          fill={segment.layer.id === "other" ? "url(#usage-other-stripes)" : LAYER_FILL[segment.layer.id]}
        >
          <title>{segmentTitle(segment.layer)}</title>
        </rect>
      {/if}
    {/each}
  </svg>
{/if}

{#if legendLayers.length > 0}
  <ul class="grid gap-2">
    {#each legendLayers as layer (layer.id)}
      <li class="flex items-center gap-3 text-xs text-muted-foreground">
        <span
          class="inline-block size-3 shrink-0 rounded-control border border-border-strong"
          style={`background:${
            layer.id === "other" ? "repeating-linear-gradient(45deg, var(--fg-4) 0 2px, var(--bg-2) 2px 4px)" : LAYER_FILL[layer.id]
          }`}
          aria-hidden="true"
        ></span>
        <span class="min-w-0 flex-1 truncate">{labels[layer.id]}</span>
        <span class="tabular-nums text-foreground">{formatBytes(layer.bytes)}</span>
        <span class="w-12 shrink-0 text-end tabular-nums text-muted-foreground">{percent(layer.bytes)}</span>
      </li>
    {/each}
  </ul>
{/if}
