<script lang="ts">
  import { Command as CommandPrimitive } from "bits-ui";
  import { cn } from "#lib/utils.js";

  let {
    ref = $bindable(null),
    class: className,
    ...restProps
  }: CommandPrimitive.ItemProps = $props();
</script>

<CommandPrimitive.Item
  bind:ref
  data-slot="command-item"
  class={cn(
    "flex cursor-pointer select-none items-center gap-3 rounded-control-inner px-3 py-2 text-sm text-foreground-secondary transition-colors outline-none hover:bg-muted hover:text-foreground dark:hover:bg-muted/50 data-selected:bg-brand/10 data-selected:text-foreground dark:data-selected:bg-brand/20 data-disabled:pointer-events-none data-disabled:opacity-50",
    className,
  )}
  {...restProps}
/>
