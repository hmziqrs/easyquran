<script lang="ts">
  import { cn } from "#lib/utils.js";
  import Band from "./Band.svelte";
  import type { HTMLAttributes } from "svelte/elements";
  import type { Snippet } from "svelte";

  let {
    width = "default",
    border = true,
    tight = false,
    class: className = "",
    children,
    ...rest
  }: {
    width?: "default" | "narrow" | "wide";
    border?: boolean;
    tight?: boolean;
    class?: string;
    children: Snippet;
  } & HTMLAttributes<HTMLElement> = $props();
</script>

<Band
  tone="page"
  pad="none"
  {width}
  rule={border}
  class={cn(tight ? "py-12" : "py-16 md:py-24", className)}
  contentClass="px-6 md:px-6 lg:px-6 xl:px-6"
  {...rest}
>
  {@render children()}
</Band>
