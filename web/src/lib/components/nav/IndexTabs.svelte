<script lang="ts">
  import { cn } from "#lib/utils.js";
  import type { IndexTab, IndexTabId } from "./index-tabs.js";

  let {
    tabs,
    active,
    label,
    count,
    class: className = "",
  }: {
    tabs: readonly IndexTab[];
    active: IndexTabId;
    label: string;
    count?: string;
    class?: string;
  } = $props();
</script>

<div
  data-index-tabs
  class={cn(
    "flex min-w-0 items-stretch gap-6 overflow-x-auto border-b border-border overflow-y-hidden [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
    className,
  )}
>
  <nav aria-label={label} class="flex flex-none items-stretch gap-6">
    {#each tabs as tab (tab.id)}
      <a
        href={tab.href}
        data-sveltekit-preload-data="hover"
        aria-current={tab.id === active ? "page" : undefined}
        class={cn(
          "-mb-px flex flex-none items-center border-b-2 py-3 text-body font-medium transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus-ring",
          tab.id === active
            ? "border-primary text-foreground"
            : "border-transparent text-muted-foreground hover:text-foreground",
        )}>{tab.label}</a
      >
    {/each}
  </nav>
  {#if count}
    <span class="ms-auto flex flex-none items-center text-sm text-muted-foreground">{count}</span>
  {/if}
</div>
