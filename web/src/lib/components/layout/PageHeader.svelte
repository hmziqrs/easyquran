<script lang="ts">
  import type { Snippet } from "svelte";
  import Eyebrow from "#lib/components/text/Eyebrow.svelte";

  let {
    title,
    eyebrow,
    lede,
    meta,
    children,
  }: {
    title: string;
    eyebrow?: string;
    lede?: string;
    meta?: string;
    children?: Snippet;
  } = $props();
</script>

<header class="flex flex-col gap-3">
  {#if eyebrow}<Eyebrow>{eyebrow}</Eyebrow>{/if}
  <h1 class="text-title text-foreground">{title}</h1>
  {#if lede}<p class="text-lede text-foreground-secondary">{lede}</p>{/if}
  {#if meta}<p class="text-sm text-muted-foreground">{meta}</p>{/if}
  {@render children?.()}
</header>
