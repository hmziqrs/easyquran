<script lang="ts">
  import { Notice, OutlineCard, SectionHead, Tag } from "@hmziqrs/brand-svelte";
  import { tick } from "svelte";
  import { browser } from "$app/env";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import { OfflinePack } from "#lib/components/index.js";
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
  import { cn, formatBytes } from "#lib/utils.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import UsageBar from "./UsageBar.svelte";
  import StorageArtifactRow from "./StorageArtifactRow.svelte";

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
  const quotaHigh = $derived(isQuotaHigh(usage, quota));
  const capHigh = $derived(isTranslationCapHigh(layers));

  let confirmingAll = $state(false);
  let busyAll = $state(false);
  let actionNotice = $state<string | null>(null);
  let refocusRemoveAll = $state(false);
  let downloadsHeading = $state<HTMLHeadingElement>();
  let persistHeading = $state<HTMLHeadingElement>();
  let removeAllButton = $state<HTMLButtonElement>();
  let confirmAllButton = $state<HTMLButtonElement>();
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

  const quiet =
    "rounded-pill border border-border bg-surface px-4 py-2 text-sm font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground disabled:cursor-not-allowed disabled:opacity-50";
  const danger =
    "rounded-pill border border-danger/50 px-4 py-2 text-sm font-medium text-danger transition-colors hover:bg-danger/10";
  const dangerConfirm =
    "rounded-pill border border-danger bg-danger/10 px-4 py-2 text-sm font-medium text-danger transition-colors hover:bg-danger/20";
</script>

<div {id} tabindex="-1" class="flex max-w-[46rem] scroll-mt-24 flex-col gap-6">
  <SectionHead
    title={heading}
    lede={copy.intro}
    size="md"
    layout="stack"
    more={{ label: copy.downloadsLink, href: downloadsHref }}
  />

  {#if phase === "boot"}
    <p class="text-sm text-muted-foreground" role="status">{copy.loading}</p>
  {:else if phase === "error"}
    <div class="flex flex-col gap-4">
      <Notice tone="destructive" title={copy.error} />
      <div>
        <button type="button" onclick={() => report.refresh()} class={quiet}>
          {copy.retry}
        </button>
      </div>
    </div>
  {:else}
    <OutlineCard class="gap-4 bg-surface" aria-label={copy.usage}>
      <div class="flex flex-col gap-1">
        {#if quota !== null}
          <p class="text-base font-medium tabular-nums text-foreground">{usedLabel}</p>
          <p class="text-sm tabular-nums text-muted-foreground">
            {copy.quotaNote(formatBytes(quota))}
          </p>
        {:else}
          <p class="text-base font-medium text-foreground">{copy.usage}</p>
        {/if}
      </div>

      <UsageBar {layers} labels={copy.layers} usageBytes={quota !== null ? usage : null} {usedLabel} />

      {#if quotaHigh}
        <Notice tone="destructive" title={copy.quotaWarning} />
      {/if}
      {#if capHigh}
        <Notice tone="info" title={copy.capNote} />
      {/if}
      <p class="text-sm text-muted-foreground">{copy.estimateNote}</p>
    </OutlineCard>

    <div class="divide-y divide-border overflow-hidden rounded-card border border-border bg-surface">
      {#if opfsAbsent}
        <div class="p-4 sm:px-6">
          <Notice tone="info" title={copy.opfsAbsent} />
        </div>
      {/if}

      <section aria-label={copy.persistHeading} class="divide-y divide-border">
        <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
          <div class="flex min-w-0 flex-col gap-1">
            <h3 class="text-sm font-medium text-foreground" tabindex="-1" bind:this={persistHeading}>
              {copy.persistHeading}
            </h3>
            <p aria-live="polite" class="text-sm text-muted-foreground">
              {#if report.persisted === true}
                {copy.persistGranted}
              {:else if persistDeclined && report.persisted === false}
                {copy.persistDeclined}
              {:else if report.persisted === false}
                {copy.persistDenied}
              {:else}
                {copy.persistUnavailable}
              {/if}
            </p>
          </div>
          {#if report.persisted === false && !persistDeclined}
            <button
              type="button"
              disabled={persistBusy}
              onclick={requestPersist}
              class={cn(quiet, "shrink-0")}
            >
              {copy.persistRequest}
            </button>
          {/if}
        </div>
      </section>

      {#if arabicArtifacts.length > 0}
        <section aria-label={copy.requiredGroup} class="divide-y divide-border">
          <div class="flex flex-col gap-1 px-4 py-4 sm:px-6">
            <h3 class="text-sm font-medium text-foreground">{copy.requiredGroup}</h3>
            <p class="text-sm text-muted-foreground">{copy.requiredNote}</p>
          </div>
          {#each arabicArtifacts as artifact (artifact.id)}
            <div class="flex items-center justify-between gap-4 px-4 py-4 sm:px-6">
              <div class="flex min-w-0 flex-wrap items-center gap-2">
                <span class="truncate text-sm text-foreground">{artifactName(artifact.id)}</span>
                <Tag>{storeLabelFor(artifact.store)}</Tag>
              </div>
              <span class="shrink-0 text-end text-sm tabular-nums text-muted-foreground">
                {formatBytes(artifact.sizeBytes)}
              </span>
            </div>
          {/each}
        </section>
      {/if}

      <section aria-label={copy.downloadsHeading} class="divide-y divide-border">
        <div class="px-4 py-4 sm:px-6">
          <h3
            class="text-sm font-medium text-foreground"
            tabindex="-1"
            bind:this={downloadsHeading}
          >
            {copy.downloadsHeading}
          </h3>
        </div>
        {#if translationArtifacts.length === 0}
          <div class="px-4 py-4 sm:px-6">
            <p class="text-sm text-muted-foreground">{copy.empty}</p>
          </div>
        {:else}
          {#each translationArtifacts as artifact (artifact.id)}
            <div class="px-4 sm:px-6">
              <StorageArtifactRow
                {artifact}
                name={artifactName(artifact.id)}
                language={artifactLanguage(artifact.id)}
                inUse={inUseIds.has(artifact.id)}
                {copy}
                {locale}
                onremove={removeOne}
              />
            </div>
          {/each}
        {/if}
        <div class="flex flex-wrap items-center gap-3 px-4 py-4 sm:px-6" aria-live="polite">
          {#if confirmingAll}
            <span class="text-sm text-muted-foreground">{copy.removeAllConfirm}</span>
            <button
              type="button"
              bind:this={confirmAllButton}
              onclick={confirmRemoveAll}
              onkeydown={onKeydown}
              class={dangerConfirm}
            >
              {copy.removeConfirmAction}
            </button>
            <button
              type="button"
              onclick={cancelConfirmAll}
              onkeydown={onKeydown}
              class={quiet}
            >
              {copy.removeCancel}
            </button>
          {:else}
            {#if translationArtifacts.length > 0}
              <button
                type="button"
                bind:this={removeAllButton}
                onclick={() => (confirmingAll = true)}
                class={danger}
              >
                {copy.removeAll}
              </button>
            {/if}
            {#if actionNotice}
              <span class="text-sm text-muted-foreground">{actionNotice}</span>
            {/if}
          {/if}
        </div>
      </section>

      <section aria-label={copy.offlinePack.heading} class="divide-y divide-border">
        <div class="flex flex-col gap-2 px-4 py-4 sm:px-6">
          <OfflinePack copy={copy.offlinePack} headingTag="h3" />
          <p class="text-sm text-muted-foreground">{copy.offlinePackNote}</p>
        </div>
      </section>

      <div class="flex flex-wrap items-center gap-3 px-4 py-4 sm:px-6">
        <button
          type="button"
          disabled={!hasController || clearingPages}
          title={hasController ? undefined : copy.clearPagesUnavailable}
          onclick={clearPages}
          class={quiet}
        >
          {copy.clearPages}
        </button>
        {#if clearedPages}
          <span class="text-sm text-muted-foreground" aria-live="polite">{copy.clearPagesDone}</span>
        {/if}
        {#if !hasController}
          <span class="sr-only">{copy.clearPagesUnavailable}</span>
        {/if}
      </div>
    </div>

    <p class="text-sm text-muted-foreground">{copy.retentionNote}</p>
  {/if}
</div>
