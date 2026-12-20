<script lang="ts">
  import { commandPalette } from "#lib/stores/command-palette.svelte.js";
  import { loadPalette } from "./palette-loader";
  import { Icon } from "#lib/components/icon/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";
  import { cn } from "#lib/utils.js";

  let {
    class: className,
    label = "Search",
    text,
    inert: isInert = false,
    variant = "icon",
  }: {
    class?: string;
    label?: string;
    text?: string;
    inert?: boolean;
    variant?: "icon" | "pill";
  } = $props();
</script>

{#if variant === "pill"}
  <button
    type="button"
    onclick={() => commandPalette.show()}
    onpointerenter={() => void loadPalette()}
    onfocus={() => void loadPalette()}
    aria-label={label}
    aria-keyshortcuts="Meta+K Control+K"
    title={`${label} (⌘K)`}
    inert={isInert || undefined}
    aria-hidden={isInert || undefined}
    class={cn(
      "group flex h-10 min-w-0 flex-grow items-center gap-3 rounded-control border border-border px-4 text-start transition-colors duration-150 hover:border-border-strong hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring dark:hover:bg-muted/50",
      className,
    )}
  >
    <Icon name="search" size={17} class="flex-none text-muted-foreground" title={label} />
    <span class="min-w-0 flex-grow truncate text-body text-muted-foreground">{text ?? label}</span>
    <span
      class="hidden flex-none items-center gap-1 rounded-pill border border-border px-2 py-1 text-xs font-medium text-muted-foreground sm:flex"
      aria-hidden="true"
    >
      <span>⌘</span><span>K</span>
    </span>
  </button>
{:else}
  <TooltipProvider delayDuration={300}>
    <Tooltip>
      <TooltipTrigger>
        {#snippet child({ props })}
          <button
            {...props}
            type="button"
            onclick={() => commandPalette.show()}
            onpointerenter={() => void loadPalette()}
            onfocus={() => void loadPalette()}
            aria-label={label}
            aria-keyshortcuts="Meta+K Control+K"
            inert={isInert || undefined}
            aria-hidden={isInert || undefined}
            class={cn(
              "inline-flex size-9 items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring dark:hover:bg-muted/50",
              className,
            )}
          >
            <Icon name="search" size={18} />
          </button>
        {/snippet}
      </TooltipTrigger>
      <TooltipContent>{label} (⌘K)</TooltipContent>
    </Tooltip>
  </TooltipProvider>
{/if}
