<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import ChevronsLeft from "@lucide/svelte/icons/chevrons-left";
  import ChevronsRight from "@lucide/svelte/icons/chevrons-right";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Loader2 from "@lucide/svelte/icons/loader-2";
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import SkipBack from "@lucide/svelte/icons/skip-back";
  import SkipForward from "@lucide/svelte/icons/skip-forward";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import X from "@lucide/svelte/icons/x";
  import { clamp } from "es-toolkit";
  import TabStrip from "@hmziqrs/brand-svelte/components/tab-strip.svelte";
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import { audio } from "#lib/audio/engine.svelte.js";
  import {
    AUDIO_CATALOGUE,
    reciterById,
    type AudioRecording,
  } from "#lib/audio/catalogue.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import { removeCachedAudioFiles } from "#lib/audio/offline.js";
  import { OFFLINE_AUDIO_MAX_BYTES, PLAYBACK_RATES } from "#lib/audio/policy.js";
  import { peekQuranData } from "#lib/data/quran-data-client.js";
  import { routeContextFromParams, surahAyahPathFor } from "#lib/data/quran.js";
  import { getAudioCopy } from "#lib/i18n/audio-copy.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Sheet, SheetContent } from "#lib/components/ui/sheet/index.js";
  import { TooltipProvider } from "#lib/components/ui/tooltip/index.js";
  import { cn } from "#lib/utils.js";
  import AudioIconButton from "./AudioIconButton.svelte";
  import RepeatPanel from "./RepeatPanel.svelte";

  const copy = getAudioCopy();
  const WINDOW = 30;

  let minimized = $state(false);
  let activeTab = $state("playback");
  let notice = $state<string | null>(null);
  let busy = $state(false);
  let dockHeight = $state(0);

  const recording = $derived(audio.recording);
  const item = $derived(audio.item);
  const queue = $derived(audio.queue);
  const playing = $derived(audio.status === "playing" || audio.status === "loading");
  const loading = $derived(audio.status === "loading");
  const docked = $derived(Boolean(queue && recording && item));

  const surahEntry = $derived(item ? peekQuranData()?.surahByNum(item.surah) : undefined);
  const surahName = $derived.by(() => {
    if (!item) return "";
    if (!surahEntry) return copy.surahFallback(item.surah);
    if (copy.locale === "ar") return surahEntry.arabic;
    return surahEntry.name;
  });

  const reciterName = $derived(
    recording ? (reciterById(recording.reciterId)?.name ?? recording.label) : "",
  );
  const attributionText = $derived(
    recording ? attributionIn(copy.locale, recording) : "",
  );
  const readerHref = $derived.by(() => {
    if (!item || !surahEntry) return null;
    return surahAyahPathFor(routeContextFromParams(page.params), surahEntry, item.ayah);
  });

  const panelSurah = $derived(audio.repeatRequest?.surah ?? item?.surah ?? 0);
  const ayahCount = $derived(peekQuranData()?.surahByNum(panelSurah)?.ayahCount ?? 0);

  const progressPct = $derived.by(() => {
    if (audio.durationSec <= 0) return 0;
    return clamp((audio.positionSec / audio.durationSec) * 100, 0, 100);
  });

  const windowItems = $derived.by(() => {
    if (!queue) return [];
    const start = Math.max(0, queue.index - WINDOW);
    const end = Math.min(queue.items.length, queue.index + WINDOW + 1);
    return queue.items.slice(start, end).map((entry, offset) => ({
      entry,
      index: start + offset,
    }));
  });

  const speedOptions = PLAYBACK_RATES.map((rate) => ({
    value: String(rate),
    label: `${rate}×`,
  }));

  const sheetSide = $derived(copy.direction === "rtl" ? "left" : "right");

  function attributionIn(locale: UiLocale, source: AudioRecording): string {
    return locale === "ar" ? source.attribution.ar : source.attribution.en;
  }

  function megabytes(bytes: number): number {
    return Math.round(bytes / (1024 * 1024));
  }

  function formatTime(sec: number): string {
    if (!Number.isFinite(sec) || sec <= 0) return "0:00";
    const total = Math.floor(sec);
    const mins = Math.floor(total / 60);
    const secs = total % 60;
    return `${mins}:${String(secs).padStart(2, "0")}`;
  }

  function statusText(): string | null {
    if (audio.status === "error") return copy.error;
    if (audio.status === "loading" && audio.attempt > 0) return copy.retrying(audio.attempt);
    if (audio.status === "loading") return copy.loading;
    return null;
  }

  function subtitleText(): string {
    const status = statusText();
    if (status) return status;
    if (audio.repeatStep) {
      return copy.repeatProgress(
        audio.repeatStep.ayah,
        audio.repeatStep.pass,
        audio.repeatStep.passes,
      );
    }
    if (audio.rate !== 1) return `${reciterName} · ${audio.rate}×`;
    return reciterName;
  }

  function onSpeedChange(value: string): void {
    const parsed = Number(value);
    if (Number.isFinite(parsed)) audio.setRate(parsed);
  }

  async function saveOffline(): Promise<void> {
    busy = true;
    const result = await audio.cacheQueue();
    busy = false;
    if (result === "ok") notice = copy.offlineSaved;
    else if (result === "limit") notice = copy.offlineLimit(megabytes(OFFLINE_AUDIO_MAX_BYTES));
    else notice = copy.offlineFailed;
  }

  async function clearOffline(): Promise<void> {
    await removeCachedAudioFiles();
    notice = copy.offlineCleared;
  }

  let lastRepeatSeq = 0;
  $effect(() => {
    const seq = audio.repeatRequest?.seq ?? 0;
    if (seq > lastRepeatSeq) {
      lastRepeatSeq = seq;
      activeTab = "repeat";
      minimized = false;
    }
  });

  onMount(() => {
    audio.hydrate();
    return () => {
      audio.pause();
    };
  });

  $effect(() => {
    const root = document.documentElement;
    root.style.setProperty("--eq-dock-h", `${docked ? dockHeight : 0}px`);
    return () => root.style.removeProperty("--eq-dock-h");
  });

  $effect(() => {
    let disposed = false;
    const handles: { unregister(): void }[] = [];
    void import("#lib/hotkeys.svelte.js").then(({ registerHotkey }) => {
      if (disposed) return;
      handles.push(
        registerHotkey("Mod+Shift+Space", (event) => {
          if (event.isComposing) return;
          event.preventDefault();
          audio.toggle();
        }),
      );
      handles.push(
        registerHotkey("Mod+Shift+ArrowRight", (event) => {
          if (event.isComposing) return;
          event.preventDefault();
          audio.next();
        }),
      );
      handles.push(
        registerHotkey("Mod+Shift+ArrowLeft", (event) => {
          if (event.isComposing) return;
          event.preventDefault();
          audio.prev();
        }),
      );
    });
    return () => {
      disposed = true;
      for (const handle of handles) handle.unregister();
    };
  });
</script>

{#if queue && recording && item}
  <TooltipProvider delayDuration={300}>
    {#if minimized}
      <section
        aria-label={copy.dockLabel}
        dir={copy.direction}
        bind:offsetHeight={dockHeight}
        class="pointer-events-none fixed inset-x-0 bottom-0 z-40 flex justify-end px-4 pb-[calc(env(safe-area-inset-bottom)+1rem)] sm:px-6"
      >
        <div
          class="pointer-events-auto relative overflow-hidden rounded-card border border-border bg-popover/95 backdrop-blur-md"
        >
          <div class="h-1 w-full bg-border/60" aria-hidden="true">
            <div
              class="h-full bg-brand transition-[width] duration-150"
              style:width={`${progressPct}%`}
            ></div>
          </div>
          <div class="flex items-center gap-2 px-2 py-2">
            <AudioIconButton
              label={playing ? copy.pause : copy.play}
              active={playing}
              onclick={() => audio.toggle()}
            >
              {#if loading}
                <Loader2 class="size-4 animate-spin motion-reduce:animate-none" aria-hidden="true" />
              {:else if playing}
                <Pause class="size-4" aria-hidden="true" />
              {:else}
                <Play class="size-4" aria-hidden="true" />
              {/if}
            </AudioIconButton>

            <button
              type="button"
              onclick={() => (minimized = false)}
              class="flex h-9 min-w-0 items-center gap-2 rounded-control px-3 text-start transition-colors hover:bg-foreground/5 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
            >
              <span
                class={cn(
                  "max-w-32 truncate text-sm font-medium text-foreground",
                  copy.locale === "ar" && "font-arabic-ui",
                )}
              >
                {surahName}
              </span>
              <span class="shrink-0 text-xs tabular-nums text-muted-foreground">
                {item.ayah}
              </span>
            </button>

            <div class="flex items-center gap-1">
              <AudioIconButton label={copy.expand} onclick={() => (minimized = false)}>
                <ChevronUp class="size-4" aria-hidden="true" />
              </AudioIconButton>
              <AudioIconButton label={copy.close} onclick={() => audio.close()}>
                <X class="size-4" aria-hidden="true" />
              </AudioIconButton>
            </div>
          </div>
        </div>
      </section>
    {:else}
      <section
        aria-label={copy.dockLabel}
        dir={copy.direction}
        bind:offsetHeight={dockHeight}
        class="pointer-events-none fixed inset-x-0 bottom-0 z-40 px-4 pb-[calc(env(safe-area-inset-bottom)+1rem)] sm:px-6"
      >
        <div
          class="pointer-events-auto mx-auto w-full max-w-xl overflow-hidden rounded-card border border-border bg-popover/95 backdrop-blur-md"
        >
          <div class="relative h-1 w-full bg-border/60">
            <input
              type="range"
              aria-label={copy.seek}
              min="0"
              max={audio.durationSec || 0}
              step="0.1"
              value={audio.positionSec}
              oninput={(event) => audio.seek(Number(event.currentTarget.value))}
              class="peer absolute -top-2 inset-x-0 z-10 h-4 w-full cursor-pointer opacity-0"
            />
            <div
              class="pointer-events-none h-full w-full peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-focus-ring"
            >
              <div
                class="h-full bg-brand transition-[width] duration-150"
                style:width={`${progressPct}%`}
              ></div>
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-2 px-3 py-2 sm:flex-nowrap sm:gap-3 sm:px-4 sm:py-3">
            <div class="order-2 flex shrink-0 items-center gap-1 sm:order-1">
              <AudioIconButton label={copy.previous} onclick={() => audio.prev()}>
                <SkipBack class="size-4 rtl:scale-x-[-1]" aria-hidden="true" />
              </AudioIconButton>
              <AudioIconButton
                label={playing ? copy.pause : copy.play}
                active
                onclick={() => audio.toggle()}
              >
                {#if loading}
                  <Loader2
                    class="size-4 animate-spin motion-reduce:animate-none"
                    aria-hidden="true"
                  />
                {:else if playing}
                  <Pause class="size-4" aria-hidden="true" />
                {:else}
                  <Play class="size-4" aria-hidden="true" />
                {/if}
              </AudioIconButton>
              <AudioIconButton label={copy.next} onclick={() => audio.next()}>
                <SkipForward class="size-4 rtl:scale-x-[-1]" aria-hidden="true" />
              </AudioIconButton>
            </div>

            <div class="order-1 min-w-0 flex-1 basis-full sm:order-2 sm:basis-auto" aria-live="polite">
              <div class="flex items-baseline gap-2">
                {#if readerHref}
                  <a
                    href={readerHref}
                    class={cn(
                      "truncate text-sm font-medium text-foreground transition-colors hover:text-brand-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
                      copy.locale === "ar" && "font-arabic-ui",
                    )}
                  >
                    {surahName}
                  </a>
                {:else}
                  <span
                    class={cn(
                      "truncate text-sm font-medium text-foreground",
                      copy.locale === "ar" && "font-arabic-ui",
                    )}
                  >
                    {surahName}
                  </span>
                {/if}
                <span class="shrink-0 text-xs tabular-nums text-muted-foreground">
                  {copy.ayah(item.ayah)}
                </span>
              </div>
              <p
                class={cn(
                  "truncate text-xs",
                  audio.repeatStep ? "text-brand-ink" : "text-muted-foreground",
                )}
              >
                {subtitleText()}
              </p>
            </div>

            <div class="order-3 ms-auto flex shrink-0 items-center gap-1 sm:ms-0">
              {#if audio.status === "error"}
                <AudioIconButton label={copy.retry} onclick={() => audio.retry()}>
                  <RotateCcw class="size-4" aria-hidden="true" />
                </AudioIconButton>
              {/if}
              <AudioIconButton
                label={copy.options}
                active={audio.panelOpen || audio.repeatStep !== null}
                expanded={audio.panelOpen}
                controls="audio-advanced-sheet"
                onclick={() => audio.setPanelOpen(!audio.panelOpen)}
              >
                <SlidersHorizontal class="size-4" aria-hidden="true" />
              </AudioIconButton>
              <AudioIconButton label={copy.collapse} onclick={() => (minimized = true)}>
                <ChevronDown class="size-4" aria-hidden="true" />
              </AudioIconButton>
              <AudioIconButton label={copy.close} onclick={() => audio.close()}>
                <X class="size-4" aria-hidden="true" />
              </AudioIconButton>
            </div>
          </div>
        </div>
      </section>
    {/if}

    <Sheet open={audio.panelOpen} onOpenChange={(open) => audio.setPanelOpen(open)}>
      <SheetContent
        id="audio-advanced-sheet"
        side={sheetSide}
        showCloseButton={false}
        dir={copy.direction}
        class="flex w-full flex-col gap-0 border-border p-0 sm:max-w-md"
      >
        <header class="flex items-start justify-between gap-3 border-b border-border px-4 py-4">
          <div class="min-w-0 flex-1">
            <h2
              class={cn(
                "truncate text-base font-medium text-foreground",
                copy.locale === "ar" && "font-arabic-ui",
              )}
            >
              {surahName} · {copy.ayah(item.ayah)}
            </h2>
            <p class="mt-1 truncate text-xs text-muted-foreground">
              {reciterName} · {recording.label}
            </p>
          </div>
          <AudioIconButton label={copy.close} side="bottom" onclick={() => audio.setPanelOpen(false)}>
            <X class="size-4" aria-hidden="true" />
          </AudioIconButton>
        </header>

        <div class="flex-1 overflow-y-auto px-4 py-4">
          <TabStrip
            variant="line"
            driver="panel"
            value={activeTab}
            onvaluechange={(value) => (activeTab = value)}
            label={copy.options}
            items={[
              { value: "playback", label: copy.playbackTab },
              { value: "queue", label: copy.queue, count: queue.items.length },
              { value: "repeat", label: copy.repeatTitle },
            ]}
            panel={dockPanel}
          />
        </div>
      </SheetContent>
    </Sheet>
  </TooltipProvider>

  {#snippet dockPanel(item: { value: string })}
    {#if item.value === "playback"}
      {@render playbackTab()}
    {:else if item.value === "queue"}
      {@render queueTab()}
    {:else}
      {@render repeatTab()}
    {/if}
  {/snippet}

  {#snippet playbackTab()}
    <div class="flex flex-col gap-6">
      <div class="flex flex-col gap-2">
        <input
          type="range"
          aria-label={copy.seek}
          min="0"
          max={audio.durationSec || 0}
          step="0.1"
          value={audio.positionSec}
          oninput={(event) => audio.seek(Number(event.currentTarget.value))}
          class="h-2 w-full cursor-pointer accent-brand"
        />
        <div class="flex items-center justify-between text-xs tabular-nums text-muted-foreground">
          <span>{formatTime(audio.positionSec)}</span>
          <span>{formatTime(audio.durationSec)}</span>
        </div>
        <div class="flex items-center justify-center gap-2 pt-2">
          <AudioIconButton label={copy.previousSurah} onclick={() => audio.prevSurah()}>
            <ChevronsLeft class="size-4 rtl:scale-x-[-1]" aria-hidden="true" />
          </AudioIconButton>
          <AudioIconButton label={copy.previous} onclick={() => audio.prev()}>
            <SkipBack class="size-4 rtl:scale-x-[-1]" aria-hidden="true" />
          </AudioIconButton>
          <AudioIconButton
            label={playing ? copy.pause : copy.play}
            active
            onclick={() => audio.toggle()}
          >
            {#if loading}
              <Loader2 class="size-4 animate-spin motion-reduce:animate-none" aria-hidden="true" />
            {:else if playing}
              <Pause class="size-4" aria-hidden="true" />
            {:else}
              <Play class="size-4" aria-hidden="true" />
            {/if}
          </AudioIconButton>
          <AudioIconButton label={copy.next} onclick={() => audio.next()}>
            <SkipForward class="size-4 rtl:scale-x-[-1]" aria-hidden="true" />
          </AudioIconButton>
          <AudioIconButton label={copy.nextSurah} onclick={() => audio.nextSurah()}>
            <ChevronsRight class="size-4 rtl:scale-x-[-1]" aria-hidden="true" />
          </AudioIconButton>
        </div>
      </div>

      {#if audio.status === "error"}
        <Notice tone="warning" title={copy.error}>
          <div class="mt-2">
            <Button variant="quiet" size="sm" class="rounded-control" onclick={() => audio.retry()}>
              {copy.retry}
            </Button>
          </div>
        </Notice>
      {/if}

      <div class="flex flex-col gap-2">
        <span class="text-sm font-medium text-foreground">{copy.speed}</span>
        <TabStrip
          variant="segmented"
          driver="pressed"
          label={copy.speed}
          items={speedOptions}
          value={String(audio.rate)}
          onvaluechange={onSpeedChange}
          class="max-w-full flex-nowrap overflow-x-auto"
        />
      </div>

      {#if AUDIO_CATALOGUE.recordings.length > 0}
        <div class="flex flex-col gap-2">
          <span class="text-sm font-medium text-foreground">{copy.reciter}</span>
          <div class="flex flex-col gap-2" role="radiogroup" aria-label={copy.reciter}>
            {#each AUDIO_CATALOGUE.recordings as rec (rec.id)}
              {@const selected = rec.id === recording.id}
              {@const name = reciterById(rec.reciterId)?.name ?? rec.label}
              <button
                type="button"
                role="radio"
                aria-checked={selected}
                onclick={() => audio.setRecording(rec.id)}
                class={cn(
                  "flex flex-col gap-1 rounded-control border px-3 py-2 text-start transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
                  selected
                    ? "border-brand/40 bg-brand/10 text-brand-ink dark:bg-brand/20"
                    : "border-border text-foreground hover:bg-foreground/5",
                )}
              >
                <span class="text-sm font-medium">{name}</span>
                <span class="text-xs text-muted-foreground">{rec.label}</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      {#if readerHref}
        <a
          href={readerHref}
          onclick={() => audio.setPanelOpen(false)}
          class="inline-flex items-center gap-2 rounded-control text-sm font-medium text-brand-ink transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          <span>{copy.openAyah(item.surah, item.ayah)}</span>
          <ExternalLink class="size-4 shrink-0" aria-hidden="true" />
        </a>
      {/if}

      {#if recording.offlineAllowed}
        <div class="flex flex-col gap-2 border-t border-border pt-4">
          <div class="flex items-center gap-2">
            <Button
              variant="quiet"
              size="sm"
              class="rounded-control"
              onclick={saveOffline}
              disabled={busy || audio.caching}
            >
              {copy.offlineSave}
            </Button>
            <Button variant="ghost" size="sm" class="rounded-control" onclick={clearOffline}>
              {copy.offlineClear}
            </Button>
          </div>
          {#if notice}
            <p role="status" class="text-xs text-muted-foreground">{notice}</p>
          {/if}
        </div>
      {/if}

      <footer class="border-t border-border pt-4 text-xs text-muted-foreground">
        <p>
          {copy.attribution(reciterName, recording.licence.name)}
          {attributionText}
          <a
            href={recording.attribution.url}
            rel="noopener noreferrer"
            target="_blank"
            class="underline decoration-border underline-offset-4 transition-colors hover:text-foreground"
          >
            {copy.attributionSource}
          </a>
        </p>
      </footer>
    </div>
  {/snippet}

  {#snippet queueTab()}
    <div class="flex flex-col gap-4">
      <div class="flex items-center justify-between gap-2">
        <Button variant="quiet" size="sm" class="rounded-control" onclick={() => audio.prevSurah()}>
          {copy.previousSurah}
        </Button>
        <Button variant="quiet" size="sm" class="rounded-control" onclick={() => audio.nextSurah()}>
          {copy.nextSurah}
        </Button>
      </div>

      <ol class="grid grid-cols-4 gap-2">
        {#each windowItems as row (row.index)}
          {@const current = row.index === queue.index}
          <li>
            <button
              type="button"
              aria-current={current ? "true" : undefined}
              onclick={() => audio.jumpTo(row.index)}
              class={cn(
                "flex h-9 w-full items-center justify-center rounded-control border text-xs font-medium tabular-nums transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
                current
                  ? "border-brand/40 bg-brand/10 text-brand-ink dark:bg-brand/20"
                  : "border-border text-muted-foreground hover:bg-foreground/5 hover:text-foreground",
              )}
            >
              {row.entry.surah}:{row.entry.ayah}
            </button>
          </li>
        {/each}
      </ol>
    </div>
  {/snippet}

  {#snippet repeatTab()}
    {#if ayahCount > 0}
      <RepeatPanel surah={panelSurah} {ayahCount} recordingId={recording.id} />
    {/if}
  {/snippet}
{/if}
