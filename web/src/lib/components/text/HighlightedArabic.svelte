<script lang="ts">
  import type { Highlight } from "#lib/quran/search/types.js";
  import { highlightSegments } from "#lib/quran/search/highlights.js";
  import { cn } from "#lib/utils.js";

  let {
    text,
    highlights,
    class: className,
  }: { text: string; highlights: readonly Highlight[]; class?: string } = $props();
  const segments = $derived(highlightSegments(text, highlights));
</script>

<span
  lang="ar"
  dir="rtl"
  class={cn("text-xl text-quran-foreground", className)}
  style="font-family:var(--font-arabic);line-height:2"
>
  {#each segments as segment (`${segment.start}:${segment.end}:${segment.highlighted}`)}
    {#if segment.highlighted}
      <mark class="rounded-control bg-primary-soft text-inherit">{segment.text}</mark>
    {:else}
      {segment.text}
    {/if}
  {/each}
</span>
