<script lang="ts">
  import { Command as CommandPrimitive } from "bits-ui";
  import { cn } from "#lib/utils.js";
  import { Icon } from "#lib/components/icon/index.js";

  let {
    ref = $bindable(null),
    value = $bindable(""),
    class: className,
    ...restProps
  }: CommandPrimitive.InputProps = $props();
</script>

<div data-slot="command-input-wrapper" class="border-b border-border p-3">
  <div
    class="flex h-9 items-center gap-2 rounded-control border border-border bg-background/50 px-3 focus-within:border-border-strong"
  >
    <Icon name="search" size={16} class="shrink-0 text-muted-foreground" />
    <CommandPrimitive.Input
      bind:ref
      bind:value
      data-slot="command-input"
      class={cn(
        "w-full bg-transparent text-sm text-foreground outline-none placeholder:text-muted-foreground disabled:cursor-not-allowed disabled:opacity-50",
        className,
      )}
      {...restProps}
    />
  </div>
</div>
