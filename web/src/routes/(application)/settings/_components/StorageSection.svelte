<script lang="ts">
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
  import SettingsSection from "@hmziqrs/brand-svelte/blocks/app/settings/settings-section.svelte";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import SegmentedMeter from "@hmziqrs/brand-svelte/blocks/app/metrics/segmented-meter.svelte";
  import { tick } from "svelte";
  import { browser } from "$app/env";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import { OfflinePack } from "#lib/components/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { isArabicSourceId, QuranSourceId } from "#lib/data/quran-types.js";
  import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
  import { sourceProfile } from "#lib/quran/view/source-profiles.js";
  import { purgeUserCaches } from "#lib/offline/messages.js";
  import type { StorageArtifactInfo } from "#lib/quran/protocol.js";
  import {
    isQuotaHigh,
    isTranslationCapHigh,
    storageReport,
    type DeleteOutcome,
  } from "#lib/stores/storage-report.svelte.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import { formatBytes } from "#lib/utils.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import UsageBar from "./UsageBar.svelte";
  import StorageArtifactRow from "./StorageArtifactRow.svelte";

  const BYTES_PER_MB = 1024 * 1024;

  let {
    id,
    heading,
    copy,
  }: {
    id: string;
    heading: string;
    copy: SettingsCopy["storage"];
  } = $props();

  // SAFETY: paraglide is compiled for exactly the UI locales (en/ar in messages/), so getLocale() only ever returns a UiLocale at runtime.
  const locale = getLocale() as UiLocale;

  const report = storageReport;
  const downloadsHref = publicHref("/downloads");

  const phase = $derived(report.phase);
  const artifacts = $derived(report.artifacts);
  const layers = $derived(report.layers);
  const quota = $derived(report.quota);
  const usage = $derived(report.usage);

  const arabicArtifacts = $derived(artifacts.filter((a) => isArabicSourceId(a.id)));
  const translationArtifacts = $derived(
    artifacts
      .filter((a) => !isArabicSourceId(a.id))
      .toSorted((a, b) => b.sizeBytes - a.sizeBytes),
  );
  const inUseIds = $derived(new Set(stackedTranslations.ids));

  function opfsSupported(): boolean {
    return browser && !!navigator.storage?.getDirectory;
  }

  let opfsAbsent = $state(false);
  let hasController = $state(false);

  const usedLabel = $derived(
    usage !== null && quota !== null
      ? copy.usedOf(formatBytes(usage))
      : copy.usage,
  );
  const usedMb = $derived(usage !== null ? Math.round((usage / BYTES_PER_MB) * 10) / 10 : 0);
  const quotaMb = $derived(quota !== null ? Math.max(1, Math.round(quota / BYTES_PER_MB)) : null);
  const quotaHigh = $derived(isQuotaHigh(usage, quota));
  const capHigh = $derived(isTranslationCapHigh(layers));

  let confirmingAll = $state(false);
  let busyAll = $state(false);
  let actionNotice = $state<string | null>(null);
  let refocusRemoveAll = $state(false);
  let downloadsHeading = $state<HTMLSpanElement>();
  let persistHeading = $state<HTMLSpanElement>();
  let removeAllButton = $state<HTMLElement | null>(null);
  let confirmAllButton = $state<HTMLElement | null>(null);
  let clearingPages = $state(false);
  let clearedPages = $state(false);
  let persistBusy = $state(false);
  let persistDeclined = $state(false);

  $effect(() => {
    opfsAbsent = !opfsSupported();
    const sw = navigator.serviceWorker;
    const sync = () => {
      hasController = !!sw?.controller;
    };
    sync();
    sw?.addEventListener("controllerchange", sync);
    return () => sw?.removeEventListener("controllerchange", sync);
  });

  $effect(() => {
    report.hydrate();
    return () => report.dispose();
  });

  $effect(() => {
    if (confirmingAll && confirmAllButton) confirmAllButton.focus();
  });

  $effect(() => {
    if (refocusRemoveAll && removeAllButton) {
      removeAllButton.focus();
      refocusRemoveAll = false;
    }
  });

  function persistStatusText(): string {
    if (report.persisted === true) return copy.persistGranted;
    if (persistDeclined && report.persisted === false) return copy.persistDeclined;
    if (report.persisted === false) return copy.persistDenied;
    return copy.persistUnavailable;
  }

  function artifactName(sourceId: string): string {
    if (isArabicSourceId(sourceId)) {
      if (sourceId === QuranSourceId.AnnotatedUthmani) return copy.annotatedUthmani;
      return copy.scripts[sourceProfile(sourceId).script];
    }
    const entry = TRANSLATION_CATALOGUE_BY_ID.get(sourceId);
    if (entry) return entry.name;
    return sourceId;
  }

  function storeLabelFor(store: StorageArtifactInfo["store"]): string {
    if (store === "opfs") return copy.stores.opfs;
    if (store === "session") return copy.stores.memory;
    return copy.stores.idb;
  }

  function localizedLanguageName(code: string, fallback: string): string {
    try {
      return new Intl.DisplayNames([locale], { type: "language" }).of(code) ?? fallback;
    } catch {
      return fallback;
    }
  }

  function artifactLanguage(sourceId: string): string | null {
    if (isArabicSourceId(sourceId)) return null;
    const entry = TRANSLATION_CATALOGUE_BY_ID.get(sourceId);
    if (entry) {
      return localizedLanguageName(entry.languageCode, entry.language);
    }
    return null;
  }

  async function removeOne(artifactId: string): Promise<DeleteOutcome> {
    const outcome = await report.deleteArtifact(artifactId);
    if (outcome === "ok") {
      actionNotice = copy.removed(artifactName(artifactId));
      await tick();
      downloadsHeading?.focus();
    }
    return outcome;
  }

  function cancelConfirmAll() {
    if (busyAll) return;
    confirmingAll = false;
    refocusRemoveAll = true;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && confirmingAll) {
      event.stopPropagation();
      cancelConfirmAll();
    }
  }

  async function confirmRemoveAll() {
    if (busyAll) return;
    busyAll = true;
    const targets = translationArtifacts.filter((a) => !inUseIds.has(a.id)).length;
    const result = await report.clearAllTranslations([...inUseIds]);
    busyAll = false;
    confirmingAll = false;
    const removed = targets - result.failures;
    if (result.freedBytes > 0) actionNotice = copy.freed(formatBytes(result.freedBytes));
    else if (removed > 0) actionNotice = copy.removedAll;
    else actionNotice = copy.empty;
    if (result.failures > 0) actionNotice += ` · ${copy.busyError}`;
    await tick();
    downloadsHeading?.focus();
  }

  async function clearPages() {
    clearingPages = true;
    await purgeUserCaches();
    clearingPages = false;
    clearedPages = true;
    await report.refresh();
  }

  async function requestPersist() {
    persistBusy = true;
    const granted = await report.requestPersist();
    persistBusy = false;
    if (granted) {
      persistDeclined = false;
      persistHeading?.focus();
    } else {
      persistDeclined = true;
    }
  }
</script>

<div {id} tabindex="-1" class="flex scroll-mt-24 flex-col gap-12 outline-none">
  <SettingsSection title={heading}>
    {#snippet description()}
      <span class="block">{copy.intro}</span>
      <a
        href={downloadsHref}
        class="mt-2 inline-flex items-center gap-1 text-sm font-medium text-brand-ink underline-offset-4 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
      >
        {copy.downloadsLink}
      </a>
    {/snippet}

    {#if phase === "boot"}
      <div class="px-4 py-4 sm:px-6">
        <p class="text-sm text-muted-foreground" role="status">{copy.loading}</p>
      </div>
    {:else if phase === "error"}
      <div class="flex flex-col gap-4 px-4 py-4 sm:px-6">
        <Notice tone="destructive" title={copy.error} />
        <div>
          <Button variant="outline-ink" size="sm" onclick={() => report.refresh()}>
            {copy.retry}
          </Button>
        </div>
      </div>
    {:else}
      <div class="flex flex-col gap-4 px-4 py-4 sm:px-6" aria-label={copy.usage}>
        {#if usage !== null && quota !== null}
          <SegmentedMeter
            data-slot="usage-meter"
            label={copy.usage}
            used={usedMb}
            limit={quotaMb}
            unit="MB"
            variant="ring"
            {locale}
            limitMessage={copy.quotaWarning}
          />
          <p class="text-xs tabular-nums text-muted-foreground">
            {usedLabel} · {copy.quotaNote(formatBytes(quota))}
          </p>
        {:else}
          <p class="text-sm font-medium text-foreground">{copy.usage}</p>
        {/if}

        <UsageBar
          {layers}
          labels={copy.layers}
          usageBytes={quota !== null ? usage : null}
          {usedLabel}
        />

        {#if quotaHigh}
          <Notice tone="destructive" title={copy.quotaWarning} />
        {/if}
        {#if capHigh}
          <Notice tone="info" title={copy.capNote} />
        {/if}
        {#if opfsAbsent}
          <Notice tone="info" title={copy.opfsAbsent} />
        {/if}
        <p class="text-xs text-muted-foreground">{copy.estimateNote}</p>
      </div>

      <SettingRow orientation="horizontal">
        {#snippet label()}
          <span tabindex="-1" bind:this={persistHeading}>{copy.persistHeading}</span>
        {/snippet}
        {#snippet description()}
          <span aria-live="polite">{persistStatusText()}</span>
        {/snippet}
        {#if report.persisted === false && !persistDeclined}
          <Button
            variant="outline-ink"
            size="sm"
            disabled={persistBusy}
            onclick={requestPersist}
          >
            {copy.persistRequest}
          </Button>
        {/if}
      </SettingRow>
    {/if}
  </SettingsSection>

  {#if phase !== "boot" && phase !== "error"}
    {#if arabicArtifacts.length > 0}
      <SettingsSection title={copy.requiredGroup} description={copy.requiredNote}>
        {#each arabicArtifacts as artifact (artifact.id)}
          <div class="flex items-center justify-between gap-4 px-4 py-4 sm:px-6">
            <div class="flex min-w-0 flex-wrap items-center gap-2">
              <span class="truncate text-sm font-medium text-foreground">
                {artifactName(artifact.id)}
              </span>
              <Tag>{storeLabelFor(artifact.store)}</Tag>
            </div>
            <span class="shrink-0 text-end text-sm tabular-nums text-muted-foreground">
              {formatBytes(artifact.sizeBytes)}
            </span>
          </div>
        {/each}
      </SettingsSection>
    {/if}

    <SettingsSection description={copy.retentionNote}>
      {#snippet title()}
        <span tabindex="-1" bind:this={downloadsHeading}>{copy.downloadsHeading}</span>
      {/snippet}

      {#if translationArtifacts.length === 0}
        <div class="px-4 py-4 sm:px-6">
          <p class="text-sm text-muted-foreground">{copy.empty}</p>
        </div>
      {:else}
        {#each translationArtifacts as artifact (artifact.id)}
          <StorageArtifactRow
            {artifact}
            name={artifactName(artifact.id)}
            language={artifactLanguage(artifact.id)}
            inUse={inUseIds.has(artifact.id)}
            {copy}
            {locale}
            onremove={removeOne}
          />
        {/each}
      {/if}

      {#if translationArtifacts.length > 0 || confirmingAll || actionNotice}
        <div class="flex flex-wrap items-center gap-3 px-4 py-4 sm:px-6" aria-live="polite">
          {#if confirmingAll}
            <span class="text-sm text-muted-foreground">{copy.removeAllConfirm}</span>
            <Button
              variant="ghost"
              size="sm"
              bind:ref={confirmAllButton}
              onclick={confirmRemoveAll}
              onkeydown={onKeydown}
              class="border-destructive bg-destructive/10 text-destructive hover:bg-destructive/20"
            >
              {copy.removeConfirmAction}
            </Button>
            <Button
              variant="outline-ink"
              size="sm"
              onclick={cancelConfirmAll}
              onkeydown={onKeydown}
            >
              {copy.removeCancel}
            </Button>
          {:else}
            {#if translationArtifacts.length > 0}
              <Button
                variant="ghost"
                size="sm"
                bind:ref={removeAllButton}
                onclick={() => (confirmingAll = true)}
                class="border-destructive/40 text-destructive hover:bg-destructive/10"
              >
                {copy.removeAll}
              </Button>
            {/if}
            {#if actionNotice}
              <span class="text-sm text-muted-foreground">{actionNotice}</span>
            {/if}
          {/if}
        </div>
      {/if}
    </SettingsSection>

    <SettingsSection title={copy.offlinePack.heading} description={copy.offlinePackNote}>
      <div class="px-4 py-4 sm:px-6">
        <OfflinePack copy={copy.offlinePack} headingTag="h3" />
      </div>

      <SettingRow
        label={copy.clearPages}
        description={clearedPages ? copy.clearPagesDone : undefined}
        orientation="horizontal"
      >
        <Button
          variant="outline-ink"
          size="sm"
          disabled={!hasController || clearingPages}
          title={hasController ? undefined : copy.clearPagesUnavailable}
          onclick={clearPages}
        >
          {copy.clearPages}
        </Button>
        {#if !hasController}
          <span class="sr-only">{copy.clearPagesUnavailable}</span>
        {/if}
      </SettingRow>
    </SettingsSection>
  {/if}
</div>
