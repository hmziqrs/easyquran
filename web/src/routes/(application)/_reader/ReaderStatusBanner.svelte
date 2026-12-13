<script lang="ts">
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";

  let {
    loadFailed,
    workerDegraded,
    apiDegraded,
    quranStatusError,
    initialEmpty,
    failedPage,
    onRetry,
  }: {
    loadFailed: boolean;
    workerDegraded: boolean;
    apiDegraded: boolean;
    quranStatusError: boolean;
    initialEmpty: boolean;
    failedPage: number | null;
    onRetry: () => void;
  } = $props();

  const copy = getReaderUiCopy();
</script>

<div
  role="status"
  class="flex items-center justify-between gap-3 rounded-card border border-border bg-surface px-4 py-3 text-sm text-foreground-secondary sm:px-6"
>
  <span>
    {#if loadFailed && initialEmpty}
      {copy.shell.translationUnavailable}
    {:else if loadFailed && failedPage !== null}
      {copy.shell.pageUnavailable(failedPage)}
    {:else if workerDegraded}
      {copy.shell.offlineCopyUnavailable}
    {:else if apiDegraded}
      {copy.shell.networkUnavailable}
    {:else if quranStatusError}
      {copy.shell.offlineDataUnavailable}
    {:else}
      {copy.shell.moreAyahsUnavailable}
    {/if}
  </span>
  {#if loadFailed && (initialEmpty || failedPage !== null)}
    <button
      type="button"
      onclick={onRetry}
      aria-label={copy.shell.retry}
      class="shrink-0 rounded-pill border border-border bg-background px-3 py-1 text-xs font-medium text-foreground transition-colors hover:border-border-strong hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
    >
      {copy.shell.retry}
    </button>
  {/if}
</div>
