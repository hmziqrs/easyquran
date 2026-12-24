<script lang="ts">
  import { uniqBy } from "es-toolkit";
  import IconTile from "@hmziqrs/brand-svelte/components/icon-tile.svelte";
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import { Icon } from "#lib/components/icon/index.js";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import type { QuranData } from "#lib/data/quran-data.js";
  import type { SurahRouteContext } from "#lib/data/quran.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import {
    reader_threads_dismiss,
    reader_threads_empty,
    reader_threads_on_desktop,
    reader_threads_on_device,
    reader_threads_on_phone,
    reader_threads_on_tablet,
    reader_threads_rows_capped,
    reader_threads_rows_rejected,
    reader_threads_sync_error,
    reader_threads_verse_of,
  } from "#lib/i18n/m/reader.js";
  import { timeAgo } from "#lib/i18n/relative-time.js";
  import { resumeThread } from "#lib/reader/resume.js";
  import { deviceKind } from "#lib/sessions/device.js";
  import { handoffPlace } from "#lib/sessions/handoff.js";
  import type { DeviceKind, ReadingThread } from "#lib/sessions/schema.js";
  import { sessions } from "#lib/sessions/store.svelte.js";

  let {
    quranData,
    ctx,
    locale,
    continueLabel,
    limit = 5,
  }: {
    quranData: QuranData | undefined;
    ctx: SurahRouteContext;
    locale: UiLocale;
    continueLabel: string;
    limit?: number;
  } = $props();

  const msg = $derived({ locale });
  const kind = deviceKind();
  const DEVICE_LABEL = {
    phone: () => reader_threads_on_phone(undefined, msg),
    tablet: () => reader_threads_on_tablet(undefined, msg),
    desktop: () => reader_threads_on_desktop(undefined, msg),
  } satisfies Record<DeviceKind, () => string>;

  const threads = $derived(uniqBy(sessions.open, (thread) => thread.scope).slice(0, limit));
  const lead = $derived(threads[0]);
  const rest = $derived(threads.slice(1));

  function where(thread: ReadingThread): string {
    const ago = timeAgo(thread.updatedAt, locale);
    const place = handoffPlace(thread, { deviceId: sessions.deviceId, kind });
    if (place.kind === "here") return ago;
    if (place.kind === "named") {
      return `${reader_threads_on_device({ name: place.name }, msg)} · ${ago}`;
    }
    return `${DEVICE_LABEL[place.device]()} · ${ago}`;
  }

  function surahName(thread: ReadingThread): string {
    return quranData?.surahByNum(thread.surah)?.name ?? `Surah ${thread.surah}`;
  }

  interface ThreadProgress {
    readonly total: number;
    readonly fraction: number;
  }

  function progressOf(thread: ReadingThread): ThreadProgress {
    const total = quranData?.surahByNum(thread.surah)?.ayahCount ?? 0;
    return { total, fraction: total > 0 ? Math.min(1, thread.ayah / total) : 0 };
  }
  const dismissBtnClass =
    "inline-flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-control text-foreground-secondary transition-colors hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
</script>

{#if sessions.storageFailed}
  <Notice tone="destructive" role="status" title={reader_threads_sync_error(undefined, msg)} />
{/if}
{#if sessions.rejectedCount > 0}
  <Notice
    tone="destructive"
    role="status"
    title={reader_threads_rows_rejected({ count: sessions.rejectedCount }, msg)}
  />
{/if}
{#if sessions.cappedCount > 0}
  <Notice
    tone="warning"
    role="status"
    title={reader_threads_rows_capped({ count: sessions.cappedCount }, msg)}
  />
{/if}

{#if lead === undefined}
  <OutlineCard class="flex-row items-center gap-4">
    <IconTile tone="brand">
      <Icon name="book" size={18} />
    </IconTile>
    <p class="text-body text-foreground-secondary">{reader_threads_empty(undefined, msg)}</p>
  </OutlineCard>
{:else}
  {const progress = $derived(progressOf(lead))}
  <TooltipProvider delayDuration={300}>
  <div class="overflow-hidden rounded-card border border-border">
    <div class="flex flex-col gap-4 p-6">
      <div class="flex items-start gap-3">
        <div class="min-w-0 flex-1">
          <p class="truncate text-xl font-medium text-foreground">{surahName(lead)}</p>
          <p class="mt-1 text-sm text-foreground-secondary">
            {#if progress.total > 0}
              {reader_threads_verse_of({ ayah: lead.ayah, total: progress.total }, msg)}
            {:else}
              {lead.surah}:{lead.ayah}
            {/if}
            <span class="text-muted-foreground">· {where(lead)}</span>
          </p>
        </div>
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <button
                {...props}
                type="button"
                class={dismissBtnClass}
                aria-label={reader_threads_dismiss(undefined, msg)}
                onclick={() => sessions.dismiss(lead.id)}
              >
                <Icon name="x" size={16} />
              </button>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent>{reader_threads_dismiss(undefined, msg)}</TooltipContent>
        </Tooltip>
      </div>
      {#if progress.total > 0}
        <div
          class="h-2 w-full overflow-hidden rounded-pill bg-foreground/10"
          role="progressbar"
          aria-valuenow={lead.ayah}
          aria-valuemax={progress.total}
        >
          <div class="h-full rounded-pill bg-brand" style:width="{Math.round(progress.fraction * 100)}%"></div>
        </div>
      {/if}
      <div>
        <Button size="sm" onclick={() => resumeThread(lead, ctx)}>{continueLabel} <Icon name="arrow-right" size={16} /></Button>
      </div>
    </div>
    {#if rest.length > 0}
      <ul class="divide-y divide-border border-t border-border">
        {#each rest as thread (thread.id)}
          <li class="flex items-center gap-3 px-4 py-3 transition-colors hover:bg-surface-hover sm:px-6">
            <button
              type="button"
              class="min-w-0 flex-1 text-start"
              onclick={() => resumeThread(thread, ctx)}
            >
              <span class="block truncate text-sm font-medium text-foreground">
                {surahName(thread)} <span class="font-normal text-muted-foreground">{thread.surah}:{thread.ayah}</span>
              </span>
              <span class="text-xs text-muted-foreground">{where(thread)}</span>
            </button>
            <Tooltip>
              <TooltipTrigger>
                {#snippet child({ props })}
                  <button
                    {...props}
                    type="button"
                    class={dismissBtnClass}
                    aria-label={reader_threads_dismiss(undefined, msg)}
                    onclick={() => sessions.dismiss(thread.id)}
                  >
                    <Icon name="x" size={14} />
                  </button>
                {/snippet}
              </TooltipTrigger>
              <TooltipContent>{reader_threads_dismiss(undefined, msg)}</TooltipContent>
            </Tooltip>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  </TooltipProvider>
{/if}
