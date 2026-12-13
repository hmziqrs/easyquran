<script lang="ts">
  import { IconTile, Notice, OutlineCard } from "@hmziqrs/brand-svelte";
  import { Icon } from "#lib/components/icon/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { iconButtonVariants } from "#lib/components/ui/icon-button/index.js";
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

  const threads = $derived(sessions.open.slice(0, limit));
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
  {@const progress = progressOf(lead)}
  <div class="overflow-hidden rounded-card border border-border bg-surface">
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
        <button
          type="button"
          class={iconButtonVariants({ variant: "ghost", size: "sm" })}
          aria-label={reader_threads_dismiss(undefined, msg)}
          title={reader_threads_dismiss(undefined, msg)}
          onclick={() => sessions.dismiss(lead.id)}
        >
          <Icon name="x" size={16} />
        </button>
      </div>
      {#if progress.total > 0}
        <div
          class="h-2 w-full overflow-hidden rounded-pill bg-surface-hover"
          role="progressbar"
          aria-valuenow={lead.ayah}
          aria-valuemax={progress.total}
        >
          <div class="h-full rounded-pill bg-primary" style:width="{Math.round(progress.fraction * 100)}%"></div>
        </div>
      {/if}
      <div>
        <Button onclick={() => resumeThread(lead, ctx)} arrow>{continueLabel}</Button>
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
            <button
              type="button"
              class={iconButtonVariants({ variant: "ghost", size: "sm" })}
              aria-label={reader_threads_dismiss(undefined, msg)}
              title={reader_threads_dismiss(undefined, msg)}
              onclick={() => sessions.dismiss(thread.id)}
            >
              <Icon name="x" size={14} />
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}
