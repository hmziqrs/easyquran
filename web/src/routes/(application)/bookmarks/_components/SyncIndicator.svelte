<script lang="ts">
  import type { SyncStatus } from "#lib/sync/index.js";
  import { cn } from "#lib/utils.js";
  import type { BookmarksCopy } from "#lib/i18n/bookmarks-copy.js";

  let {
    copy,
    status,
    online: isOnline,
    syncedAt,
    storageFailed = false,
    rejected = 0,
    capped = 0,
  }: {
    copy: Pick<
      BookmarksCopy,
      "synced" | "syncing" | "syncError" | "pending" | "offline" | "saveError" | "rowsRejected" | "rowsCapped"
    >;
    status: SyncStatus;
    online: boolean;
    syncedAt: number | null;
    storageFailed?: boolean;
    rejected?: number;
    capped?: number;
  } = $props();

  function label(): string {
    if (!isOnline) return copy.offline;
    if (status.phase === "error") return copy.syncError;
    if (status.pending > 0) return copy.pending(status.pending);
    if (status.phase === "syncing" || syncedAt === null) return copy.syncing;
    return copy.synced;
  }

  function dotClass(): string {
    if (status.phase === "error") return "bg-danger";
    if (!isOnline || status.pending > 0) return "bg-border-strong";
    if (status.phase === "syncing" || syncedAt === null) return "bg-border-strong";
    return "bg-primary";
  }
</script>

<div class="flex flex-col items-end gap-1">
  <span role="status" class="inline-flex items-center gap-2 text-sm tabular-nums text-muted-foreground">
    <span class={cn("inline-block size-2 rounded-pill", dotClass())} aria-hidden="true"></span>
    {label()}
  </span>
  {#if storageFailed}
    <p role="alert" class="text-sm text-danger">{copy.saveError}</p>
  {/if}
  {#if rejected > 0}
    <p role="status" class="text-sm text-danger">{copy.rowsRejected(rejected)}</p>
  {/if}
  {#if capped > 0}
    <p role="status" class="text-sm text-muted-foreground">{copy.rowsCapped(capped)}</p>
  {/if}
</div>
