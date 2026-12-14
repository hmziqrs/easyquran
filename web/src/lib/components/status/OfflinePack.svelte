<script lang="ts">
  import { offline } from "#lib/offline/offline-store.svelte.js";
  import type { OfflinePackCopy } from "#lib/components/status/offline-pack-copy.js";
  import { cn, formatBytes } from "#lib/utils.js";

  const working = $derived(offline.status === "downloading" || offline.status === "staging");
  const disabled = $derived(offline.busy || offline.status === "unavailable");
  const savedAt = $derived(offline.activePack?.savedAt ?? null);

  let {
    copy,
    headingTag = "span",
  }: {
    copy: OfflinePackCopy;
    headingTag?: "h3" | "span";
  } = $props();

  const statusLabel = $derived(
    copy.status({ status: offline.status, entries: offline.activePack?.entries ?? null }),
  );

  async function toggle() {
    if (offline.activePack) await offline.disable();
    else await offline.enable();
  }

  function packLabel(): string {
    if (offline.busy && !working) return copy.busy;
    if (offline.status === "error") return copy.retry;
    return offline.activePack ? copy.toggleOn : copy.toggleOff;
  }

  let label = $derived(packLabel());
</script>

<section class="grid gap-2">
  <div class="flex items-center justify-between gap-2">
    <svelte:element this={headingTag} class="text-sm font-medium text-foreground">{copy.heading}</svelte:element>
    <span class="text-end text-xs text-muted-foreground" aria-live="polite">{statusLabel}</span>
  </div>
  {#if offline.activePack}
    <div class="text-xs text-muted-foreground">
      {copy.routes(offline.activePack.entries, formatBytes(offline.activePack.bytes))}{#if savedAt}
        · {copy.saved(new Date(savedAt))}{/if}
    </div>
  {/if}
  {#if offline.quota != null}
    <div class="text-xs text-muted-foreground">
      {copy.usage(formatBytes(offline.usage))}
    </div>
  {/if}
  <button
    type="button"
    {disabled}
    onclick={toggle}
    aria-pressed={!!offline.activePack}
    class={cn(
      "inline-flex h-9 items-center justify-self-start rounded-control border px-4 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
      offline.activePack
        ? "border-border text-foreground-secondary hover:border-border-strong hover:bg-brand/5 hover:text-foreground"
        : "border-transparent bg-brand text-on-brand hover:bg-brand/90",
      disabled && "cursor-not-allowed opacity-50",
    )}
  >
    {label}
  </button>
</section>
