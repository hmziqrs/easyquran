<script lang="ts">
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { StorageArtifactInfo } from "#lib/quran/protocol.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import type { DeleteOutcome } from "#lib/stores/storage-report.svelte.js";
  import { formatBytes } from "#lib/utils.js";

  const MINUTE_MS = 60_000;
  const HOUR_MS = 60 * MINUTE_MS;
  const DAY_MS = 24 * HOUR_MS;
  const MONTH_MS = 30 * DAY_MS;

  function relativeLastUsed(when: number, locale: UiLocale): string {
    const rtf = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
    const delta = when - Date.now();
    const abs = Math.abs(delta);
    if (abs < MINUTE_MS) return rtf.format(Math.round(delta / 1000), "second");
    if (abs < HOUR_MS) return rtf.format(Math.round(delta / MINUTE_MS), "minute");
    if (abs < DAY_MS) return rtf.format(Math.round(delta / HOUR_MS), "hour");
    if (abs < MONTH_MS) return rtf.format(Math.round(delta / DAY_MS), "day");
    return rtf.format(Math.round(delta / MONTH_MS), "month");
  }

  let {
    artifact,
    name,
    language,
    inUse = false,
    copy,
    locale,
    onremove,
  }: {
    artifact: StorageArtifactInfo;
    name: string;
    language: string | null;
    inUse?: boolean;
    copy: SettingsCopy["storage"];
    locale: UiLocale;
    onremove: (id: string) => Promise<DeleteOutcome>;
  } = $props();

  let confirming = $state(false);
  let busy = $state(false);
  let errorText = $state<string | null>(null);
  let refocusRemove = $state(false);
  let removeButton = $state<HTMLElement | null>(null);
  let confirmButton = $state<HTMLElement | null>(null);

  const storeLabel = $derived(storeLabelFor(artifact.store, copy.stores));

  function storeLabelFor(
    store: StorageArtifactInfo["store"],
    labels: SettingsCopy["storage"]["stores"],
  ): string {
    if (store === "opfs") return labels.opfs;
    if (store === "session") return labels.memory;
    return labels.idb;
  }

  const lastUsedLabel = $derived(
    artifact.lastUsed === null
      ? copy.neverUsed
      : copy.lastUsed(relativeLastUsed(artifact.lastUsed, locale)),
  );

  $effect(() => {
    if (confirming && confirmButton) confirmButton.focus();
  });

  $effect(() => {
    if (refocusRemove && removeButton) {
      removeButton.focus();
      refocusRemove = false;
    }
  });

  function startConfirm() {
    errorText = null;
    confirming = true;
  }

  function cancelConfirm() {
    if (busy) return;
    confirming = false;
    refocusRemove = true;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && confirming) {
      event.stopPropagation();
      cancelConfirm();
    }
  }

  function onCellFocusOut(event: FocusEvent & { currentTarget: EventTarget & HTMLDivElement }): void {
    if (!confirming || busy) return;
    const next = event.relatedTarget;
    if (next instanceof Node && event.currentTarget.contains(next)) return;
    confirming = false;
  }

  async function confirmRemove() {
    if (busy) return;
    busy = true;
    const outcome = await onremove(artifact.id);
    busy = false;
    confirming = false;
    if (outcome === "ok") {
      errorText = null;
      return;
    }
    if (outcome === "arabic") errorText = copy.arabicError;
    else if (outcome === "busy") errorText = copy.busyError;
    else errorText = copy.error;
    refocusRemove = true;
  }
</script>

<div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
  <div class="flex min-w-0 flex-1 flex-col gap-1">
    <div class="flex flex-wrap items-center gap-2">
      <span class="truncate text-sm font-medium text-foreground">{name}</span>
      {#if language}
        <Tag>{language}</Tag>
      {/if}
      <Tag tone={artifact.store === "session" ? "brand" : undefined}>{storeLabel}</Tag>
      {#if inUse}
        <Tag tone="brand">{copy.inUse}</Tag>
      {/if}
    </div>
    <div class="text-xs text-muted-foreground">
      <span class="tabular-nums">{formatBytes(artifact.sizeBytes)}</span> · {lastUsedLabel}
    </div>
  </div>

  <div
    class="flex shrink-0 flex-wrap items-center gap-2"
    aria-live="polite"
    aria-busy={busy}
    onfocusout={onCellFocusOut}
  >
    {#if confirming}
      <span class="text-sm text-muted-foreground">{copy.removeConfirmTitle(name)}</span>
      <Button
        variant="ghost"
        size="sm"
        bind:ref={confirmButton}
        disabled={busy}
        aria-busy={busy}
        onclick={confirmRemove}
        onkeydown={onKeydown}
        class="border-destructive bg-destructive/10 text-destructive hover:bg-destructive/20"
      >
        {copy.removeConfirmAction}
      </Button>
      <Button
        variant="outline-ink"
        size="sm"
        disabled={busy}
        onclick={cancelConfirm}
        onkeydown={onKeydown}
      >
        {copy.removeCancel}
      </Button>
    {:else}
      {#if errorText}
        <span class="max-w-48 truncate text-sm text-destructive" title={errorText}>
          {errorText}
        </span>
      {/if}
      <Button
        variant="outline-ink"
        size="sm"
        bind:ref={removeButton}
        disabled={inUse}
        title={inUse ? copy.inUse : copy.removeConfirmTitle(name)}
        aria-label={inUse ? `${copy.inUse} — ${copy.removeConfirmTitle(name)}` : copy.removeConfirmTitle(name)}
        onclick={startConfirm}
      >
        {copy.remove}
      </Button>
    {/if}
  </div>
</div>
