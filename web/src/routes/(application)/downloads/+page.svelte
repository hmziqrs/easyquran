<script lang="ts">
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
  import SettingsSection from "@hmziqrs/brand-svelte/blocks/app/settings/settings-section.svelte";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { Container } from "#lib/components/index.js";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import { QURAN } from "#lib/config/site.js";
  import { isArabicSourceId, QuranSourceId } from "#lib/data/quran-types.js";
  import OfflinePack from "#lib/components/status/OfflinePack.svelte";
  import { downloadDismissal } from "#lib/components/status/download-dismissal.svelte.js";
  import { quranRunFraction, toPercent } from "#lib/components/status/download-progress.js";
  import { getDownloadsCopy, type DownloadRowState } from "#lib/i18n/downloads-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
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
  import UsageBar from "#src/routes/(application)/settings/_components/UsageBar.svelte";
  import StorageArtifactRow from "#src/routes/(application)/settings/_components/StorageArtifactRow.svelte";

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
      hasController = Boolean(sw?.controller);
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

  function stateTone(state: DownloadRowState): "brand" | "success" | "destructive" | undefined {
    if (state === "downloading") return "brand";
    if (state === "ready") return "success";
    if (state === "missing") return "destructive";
    return undefined;
  }
</script>

<svelte:head>
  <title>{copy.title} · EasyQuran</title>
  <meta name="robots" content="noindex, follow" />
</svelte:head>

{#snippet progressBar(pct: number, label: string)}
  <div
    role="progressbar"
    aria-label={label}
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={pct}
    class="h-2 w-full overflow-hidden rounded-pill bg-foreground/10"
  >
    <div
      class="h-full rounded-pill bg-brand transition-[width] duration-150 ease-out"
      style:width={`${pct}%`}
    ></div>
  </div>
{/snippet}

{#snippet dbRow(row: DbRow)}
  <div class="grid gap-2 px-4 py-3 sm:px-6">
    <div class="flex items-center justify-between gap-4">
      <div class="flex min-w-0 flex-wrap items-center gap-2">
        <span class="truncate text-sm font-medium text-foreground">{row.name}</span>
        <Tag tone={stateTone(row.state)}>{copy.states[row.state]}</Tag>
      </div>
      <span class="shrink-0 text-end text-xs tabular-nums text-muted-foreground">{rowDetail(row)}</span>
    </div>
    {#if row.state === "downloading"}
      {@render progressBar(rowPct(row), row.name)}
    {/if}
  </div>
{/snippet}

<Container lang={copy.locale} dir={copy.direction} class="pt-12 pb-16 md:pt-16">
  <div class="flex flex-col gap-12">
    <header class="flex flex-col gap-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <h1 class="text-title font-medium text-foreground">{copy.title}</h1>
        <Tag tone={online.online ? "success" : undefined} marker role="status">
          {online.online ? copy.online : copy.offline}
        </Tag>
      </div>
      <p class="max-w-prose text-lede text-muted-foreground">{copy.intro}</p>
    </header>

    {#if popupHidden}
      <OutlineCard class="flex-row flex-wrap items-center justify-between gap-4">
        <span class="text-sm text-muted-foreground">{copy.popupHidden}</span>
        <Button variant="secondary" size="sm" onclick={() => downloadDismissal.show()}>{copy.popupShow}</Button>
      </OutlineCard>
    {/if}

    <SettingsSection title={copy.quranHeading} description={copy.quranNote}>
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
    </SettingsSection>

    <SettingsSection title={copy.translationsHeading}>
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
    </SettingsSection>

    <SettingsSection title={copy.packHeading} description={storageCopy.offlinePackNote}>
      <div class="grid gap-3 px-4 py-4 sm:px-6">
        <OfflinePack copy={storageCopy.offlinePack} />
        {#if packWorking}
          <div class="grid gap-2">
            <span class="text-end text-xs tabular-nums text-muted-foreground">{offline.pct}%</span>
            {@render progressBar(offline.pct, storageCopy.offlinePack.heading)}
          </div>
        {/if}
      </div>
    </SettingsSection>

    <SettingsSection title={copy.appHeading}>
      <SettingRow label={copy.appOffline}>
        <span class={cn("text-sm", hasController ? "text-foreground" : "text-muted-foreground")}>
          {hasController ? copy.appActive : copy.appInactive}
        </span>
      </SettingRow>
      <SettingRow label={settings.app.installed}>
        <span class="text-sm tabular-nums text-muted-foreground">{update.installedVersion ?? "—"}</span>
      </SettingRow>
      <SettingRow label={settings.app.latest}>
        <div class="flex flex-wrap items-center gap-3">
          <span class="text-sm tabular-nums text-muted-foreground">{update.latestVersion}</span>
          <a class="text-sm text-primary underline underline-offset-4" href={publicHref("/changelog")}>
            {settings.app.whatsNew}
          </a>
        </div>
      </SettingRow>
    </SettingsSection>

    <SettingsSection title={settings.nav.storage}>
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
          <div class="mt-4">
            <UsageBar layers={report.layers} labels={storageCopy.layers} usageBytes={report.usage} {usedLabel} />
          </div>
        {/if}
      </div>
    </SettingsSection>
  </div>
</Container>
