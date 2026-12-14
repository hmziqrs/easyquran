<script lang="ts">
  import type { HTMLAttributes } from "svelte/elements";
  import { cn, type WithElementRef } from "#lib/utils.js";

  let {
    ref = $bindable(null),
    class: className,
    children,
    ...restProps
  }: WithElementRef<HTMLAttributes<HTMLSpanElement>, HTMLSpanElement> = $props();
</script>

<span
  bind:this={ref}
  data-slot="command-shortcut"
  class={cn(
    "ms-auto shrink-0 rounded-control-inner border border-border px-2 py-1 text-xs font-medium text-muted-foreground",
    className,
  )}
  {...restProps}
>
  {@render children?.()}
</span>
