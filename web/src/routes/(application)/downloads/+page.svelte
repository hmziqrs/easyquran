<script lang="ts">
  import { Notice, OutlineCard, Tag } from "@hmziqrs/brand-svelte";
  import { Container } from "#lib/components/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { QURAN } from "#lib/config/site.js";
  import { isArabicSourceId, QuranSourceId } from "#lib/data/quran-types.js";
  import { OfflinePack } from "#lib/components/status/index.js";
  import { downloadDismissal } from "#lib/components/status/download-dismissal.svelte.js";
  import { quranRunFraction, toPercent } from "#lib/components/status/download-progress.js";
  import { getDownloadsCopy, type DownloadRowState } from "#lib/i18n/downloads-copy.js";
  import { getSettingsCopy } from "#lib/i18n/settings-copy.js";
  import { online } from "#lib/offline/online.svelte.js";
  import { offline } from "#lib/offline/offline-store.svelte.js";
  import { update } from "#lib/offline/update.svelte.js";
  import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
  import { sourceProfile } from "#lib/quran/view/source-profiles.js";
  import { quran } from "#lib/stores/quran.svelte.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import { storageReport, type DeleteOutcome } from "#lib/stores/storage-report.svelte.js";
  import { cn, formatBytes } from "#lib/utils.js";
  import UsageBar from "../settings/_components/UsageBar.svelte";
  import StorageArtifactRow from "../settings/_components/StorageArtifactRow.svelte";

  const copy = getDownloadsCopy();
  const settings = getSettingsCopy(copy.locale);
  const storageCopy = settings.storage;
  const report = storageReport;

  interface DbRow {
    readonly id: string;
    readonly name: string;
    readonly state: DownloadRowState;
    readonly sizeBytes: number;
    readonly loaded: number;
  }

  let hasController = $state(false);

  $effect(() => {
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

  const quranActive = $derived(
    quran.download !== null && quran.status !== "ready" && quran.status !== "error",
  );
  const packWorking = $derived(offline.status === "downloading" || offline.status === "staging");
  const storedById = $derived(new Map(report.artifacts.map((a) => [a.id, a])));

  function sourceName(sourceId: string): string {
    if (isArabicSourceId(sourceId)) {
      if (sourceId === QuranSourceId.AnnotatedUthmani) return storageCopy.annotatedUthmani;
      return storageCopy.scripts[sourceProfile(sourceId).script];
    }
    return TRANSLATION_CATALOGUE_BY_ID.get(sourceId)?.name ?? sourceId;
  }

  function activeArabicIndex(): number {
    const d = quran.download;
    if (!quranActive || !d || !isArabicSourceId(d.script)) return -1;
    return QURAN.scripts.findIndex((s) => s.id === d.script);
  }

  function arabicState(index: number, activeIndex: number, stored: boolean): DownloadRowState {
    if (activeIndex >= 0) {
      if (index === activeIndex) return "downloading";
      if (stored || index < activeIndex) return "ready";
      return "queued";
    }
    if (stored) return "ready";
    if (report.phase === "ready") return "missing";
    return "checking";
  }

  const arabicRows = $derived.by((): DbRow[] => {
    const activeIndex = activeArabicIndex();
    return QURAN.scripts.map((script, index) => {
      const stored = storedById.get(script.id);
      const state = arabicState(index, activeIndex, stored !== undefined);
      return {
        id: script.id,
        name: sourceName(script.id),
        state,
        sizeBytes: stored?.sizeBytes ?? script.sizeBytes,
        loaded: state === "downloading" ? (quran.download?.loaded ?? 0) : 0,
      };
    });
  });

  const readyCount = $derived(arabicRows.filter((row) => row.state === "ready").length);

  function overallPct(): number {
    const d = quran.download;
    if (quranActive && d && isArabicSourceId(d.script)) {
      return toPercent(quranRunFraction(d, QURAN.scripts));
    }
    if (arabicRows.length === 0) return 0;
    return Math.round((readyCount / arabicRows.length) * 100);
  }

  const overall = $derived(overallPct());

  const pendingTranslation = $derived.by((): DbRow | null => {
    const d = quran.download;
    if (!quranActive || !d || isArabicSourceId(d.script)) return null;
    return {
      id: d.script,
      name: sourceName(d.script),
      state: "downloading",
      sizeBytes: d.total,
      loaded: d.loaded,
    };
  });

  const storedTranslations = $derived(
    report.artifacts
      .filter((a) => !isArabicSourceId(a.id) && a.id !== pendingTranslation?.id)
      .toSorted((a, b) => b.sizeBytes - a.sizeBytes),
  );
  const inUseIds = $derived(new Set(stackedTranslations.ids));

  const popupHidden = $derived(
    (quranActive && downloadDismissal.quranHidden) || (packWorking && downloadDismissal.packHidden),
  );

  function rowPct(row: DbRow): number {
    if (row.sizeBytes <= 0) return 0;
    return Math.min(100, Math.round((row.loaded / row.sizeBytes) * 100));
  }

  function rowDetail(row: DbRow): string {
    if (row.state === "downloading") {
      return copy.progress(rowPct(row), formatBytes(row.loaded), formatBytes(row.sizeBytes));
    }
    return formatBytes(row.sizeBytes);
  }

  function localizedLanguageName(code: string, fallback: string): string {
    try {
      return new Intl.DisplayNames([copy.locale], { type: "language" }).of(code) ?? fallback;
    } catch {
      return fallback;
    }
  }

  function artifactLanguage(sourceId: string): string | null {
    const entry = TRANSLATION_CATALOGUE_BY_ID.get(sourceId);
    if (!entry) return null;
    return localizedLanguageName(entry.languageCode, entry.language);
  }

  function removeTranslation(artifactId: string): Promise<DeleteOutcome> {
    return report.deleteArtifact(artifactId);
  }

  const usedLabel = $derived(
    report.usage !== null && report.quota !== null
      ? storageCopy.usedOf(formatBytes(report.usage))
      : storageCopy.usage,
  );

  const card = "divide-y divide-border overflow-hidden rounded-card border border-border bg-surface";
  const sectionHeading = "text-lg font-medium text-foreground";
</script>

<svelte:head>
  <title>{copy.title} · EasyQuran</title>
</svelte:head>

{#snippet progressBar(pct: number, label: string)}
  <div
    role="progressbar"
    aria-label={label}
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={pct}
    class="h-2 w-full overflow-hidden rounded-pill bg-surface-hover"
  >
    <div
      class="h-full rounded-pill bg-primary transition-[width] duration-150 ease-out"
      style:width={`${pct}%`}
    ></div>
  </div>
{/snippet}

{#snippet dbRow(row: DbRow)}
  <div class="grid gap-2 px-4 py-3 sm:px-6">
    <div class="flex items-center justify-between gap-4">
      <div class="flex min-w-0 flex-wrap items-center gap-2">
        <span class="truncate text-sm font-medium text-foreground">{row.name}</span>
        <Tag tone={row.state === "downloading" ? "brand" : undefined}>{copy.states[row.state]}</Tag>
      </div>
      <span class="shrink-0 text-end text-xs tabular-nums text-muted-foreground">{rowDetail(row)}</span>
    </div>
    {#if row.state === "downloading"}
      {@render progressBar(rowPct(row), row.name)}
    {/if}
  </div>
{/snippet}

<Container width="narrow" lang={copy.locale} dir={copy.direction} class="px-4 py-8 sm:px-6 md:py-12 lg:px-8">
  <div class="flex flex-col gap-8">
    <header class="flex flex-col gap-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <h1 class="text-section font-medium text-foreground">{copy.title}</h1>
        <Tag tone={online.online ? "success" : undefined} marker role="status">
          {online.online ? copy.online : copy.offline}
        </Tag>
      </div>
      <p class="max-w-prose text-lede text-muted-foreground">{copy.intro}</p>
    </header>

    {#if popupHidden}
      <OutlineCard class="flex-row flex-wrap items-center justify-between gap-4 bg-surface">
        <span class="text-sm text-muted-foreground">{copy.popupHidden}</span>
        <Button variant="secondary" size="sm" onclick={() => downloadDismissal.show()}>{copy.popupShow}</Button>
      </OutlineCard>
    {/if}

    <section class="flex flex-col gap-4" aria-labelledby="downloads-quran">
      <div class="flex flex-col gap-1">
        <h2 id="downloads-quran" class={sectionHeading}>{copy.quranHeading}</h2>
        <p class="max-w-prose text-sm text-muted-foreground">{copy.quranNote}</p>
      </div>

      <div class={card}>
        <div class="grid gap-2 px-4 py-4 sm:px-6">
          <div class="flex items-center justify-between gap-4">
            <span class="text-sm font-medium text-foreground">
              {copy.overall(readyCount, arabicRows.length)}
            </span>
            <span class="text-xs tabular-nums text-muted-foreground">{overall}%</span>
          </div>
          {@render progressBar(overall, copy.overallLabel)}
          {#if quran.status === "error" || report.phase === "error"}
            <Notice tone="destructive" role="alert" title={copy.quranError} />
          {/if}
        </div>
        {#each arabicRows as row (row.id)}
          {@render dbRow(row)}
        {/each}
      </div>

      <div class="flex flex-col gap-2">
        <h3 class="text-sm font-medium text-muted-foreground">{copy.translationsHeading}</h3>
        <div class={card}>
          {#if pendingTranslation}
            {@render dbRow(pendingTranslation)}
          {/if}
          {#each storedTranslations as artifact (artifact.id)}
            <div class="px-4 sm:px-6">
              <StorageArtifactRow
                {artifact}
                name={sourceName(artifact.id)}
                language={artifactLanguage(artifact.id)}
                inUse={inUseIds.has(artifact.id)}
                copy={storageCopy}
                locale={copy.locale}
                onremove={removeTranslation}
              />
            </div>
          {/each}
          {#if !pendingTranslation && storedTranslations.length === 0}
            <p class="px-4 py-4 text-sm text-muted-foreground sm:px-6">
              {report.phase === "ready" ? copy.translationsEmpty : copy.states.checking}
            </p>
          {/if}
        </div>
      </div>
    </section>

    <section class="flex flex-col gap-4" aria-labelledby="downloads-pack">
      <div class="flex flex-col gap-1">
        <h2 id="downloads-pack" class={sectionHeading}>{copy.packHeading}</h2>
        <p class="max-w-prose text-sm text-muted-foreground">{storageCopy.offlinePackNote}</p>
      </div>
      <div class={card}>
        <div class="grid gap-3 px-4 py-4 sm:px-6">
          <OfflinePack copy={storageCopy.offlinePack} />
          {#if packWorking}
            <div class="grid gap-2">
              <span class="text-end text-xs tabular-nums text-muted-foreground">{offline.pct}%</span>
              {@render progressBar(offline.pct, storageCopy.offlinePack.heading)}
            </div>
          {/if}
        </div>
      </div>
    </section>

    <section class="flex flex-col gap-4" aria-labelledby="downloads-app">
      <h2 id="downloads-app" class={sectionHeading}>{copy.appHeading}</h2>
      <dl class={card}>
        <div class="flex items-center justify-between gap-4 px-4 py-3 sm:px-6">
          <dt class="text-sm text-foreground">{copy.appOffline}</dt>
          <dd class={cn("text-end text-sm", hasController ? "text-foreground-secondary" : "text-muted-foreground")}>
            {hasController ? copy.appActive : copy.appInactive}
          </dd>
        </div>
        <div class="flex items-center justify-between gap-4 px-4 py-3 sm:px-6">
          <dt class="text-sm text-foreground">{settings.app.installed}</dt>
          <dd class="text-end text-sm tabular-nums text-muted-foreground">{update.installedVersion ?? "—"}</dd>
        </div>
        <div class="flex items-center justify-between gap-4 px-4 py-3 sm:px-6">
          <dt class="text-sm text-foreground">{settings.app.latest}</dt>
          <dd class="text-end text-sm tabular-nums text-muted-foreground">{update.latestVersion}</dd>
        </div>
      </dl>
    </section>

    <section class="flex flex-col gap-4" aria-labelledby="downloads-storage">
      <h2 id="downloads-storage" class={sectionHeading}>{settings.nav.storage}</h2>
      <div class={card}>
        <div class="px-4 py-4 sm:px-6">
          {#if report.usage === null && report.quota === null && report.phase !== "boot"}
            <p class="text-sm text-muted-foreground">{copy.storageUnknown}</p>
          {:else}
            <p class="text-base font-medium tabular-nums text-foreground">{usedLabel}</p>
            {#if report.quota !== null}
              <p class="mt-1 text-sm tabular-nums text-muted-foreground">
                {storageCopy.quotaNote(formatBytes(report.quota))}
              </p>
            {/if}
            <div class="mt-3">
              <UsageBar layers={report.layers} labels={storageCopy.layers} usageBytes={report.usage} {usedLabel} />
            </div>
          {/if}
        </div>
      </div>
    </section>
  </div>
</Container>
