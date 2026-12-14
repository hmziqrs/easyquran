<script lang="ts">
  import type { Snippet } from "svelte";
  import { Tooltip, TooltipContent, TooltipTrigger } from "#lib/components/ui/tooltip/index.js";
  import { cn } from "#lib/utils.js";

  let {
    label,
    onclick,
    active = false,
    disabled = false,
    pressed,
    expanded,
    controls,
    side = "top",
    class: className = "",
    children,
  }: {
    label: string;
    onclick?: () => void;
    active?: boolean;
    disabled?: boolean;
    pressed?: boolean;
    expanded?: boolean;
    controls?: string;
    side?: "top" | "bottom" | "left" | "right";
    class?: string;
    children: Snippet;
  } = $props();

  function toneClass(): string {
    if (active) {
      return "border border-brand/30 bg-brand/10 text-brand-ink hover:bg-brand/15";
    }
    return "border border-transparent text-muted-foreground hover:bg-foreground/5 hover:text-foreground";
  }
</script>

<Tooltip>
  <TooltipTrigger>
    {#snippet child({ props })}
      <button
        {...props}
        type="button"
        aria-label={label}
        aria-pressed={pressed}
        aria-expanded={expanded}
        aria-controls={controls}
        {disabled}
        {onclick}
        class={cn(
          "inline-flex size-8 shrink-0 items-center justify-center rounded-control transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring disabled:pointer-events-none disabled:opacity-40",
          toneClass(),
          className,
        )}
      >
        {@render children()}
      </button>
    {/snippet}
  </TooltipTrigger>
  <TooltipContent {side}>{label}</TooltipContent>
</Tooltip>
