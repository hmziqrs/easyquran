<script lang="ts">
  import { onMount } from "svelte";
  import { toast } from "svelte-sonner";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { Icon } from "#lib/components/icon/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { mergeProps } from "bits-ui";
  import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "#lib/components/ui/tooltip/index.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import type { SurahRouteContext } from "#lib/data/quran.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import {
    reader_bookmarks_undo,
    reader_threads_clear_all,
    reader_threads_clear_failed,
    reader_threads_cleared,
    reader_threads_completed,
    reader_threads_delete,
    reader_threads_history_empty,
    reader_threads_paused,
    reader_threads_show_more,
  } from "#lib/i18n/m/reader.js";
  import { timeAgo } from "#lib/i18n/relative-time.js";
  import { resumeThread } from "#lib/reader/resume.js";
  import type { ReadingThread } from "#lib/sessions/schema.js";
  import { sessions } from "#lib/sessions/store.svelte.js";

  let {
    quranData,
    ctx,
    locale,
    limit,
  }: {
    quranData: QuranData | undefined;
    ctx: SurahRouteContext;
    locale: UiLocale;
    limit: number;
  } = $props();

  const msg = $derived({ locale });
  let expanded = $state(false);

  const archive = $derived(sessions.archive);
  const items = $derived(expanded ? archive.items : archive.items.slice(0, limit));
  const canShowMore = $derived(
    (!expanded && archive.items.length > limit) || (expanded && archive.next !== null),
  );

  function status(thread: ReadingThread): string {
    if (thread.endReason === "completed") return reader_threads_completed(undefined, msg);
    return reader_threads_paused(undefined, msg);
  }

  const TOAST_ID = "thread-history";

  async function clearAll(): Promise<void> {
    const cleared = await sessions.clearHistory();
    if (cleared === null) {
      toast(reader_threads_clear_failed(undefined, msg), { id: TOAST_ID });
      return;
    }
    toast(reader_threads_cleared(undefined, msg), {
      id: TOAST_ID,
      action: { label: reader_bookmarks_undo(undefined, msg), onClick: () => sessions.restoreHistory(cleared) },
    });
  }

  function showMore(): void {
    if (!expanded) {
      expanded = true;
      return;
    }
    void sessions.loadArchive();
  }

  onMount(() => {
    void sessions.loadArchive(true);
  });
</script>

{#if archive.loaded && archive.items.length === 0}
  <p class="text-sm text-muted-foreground">{reader_threads_history_empty(undefined, msg)}</p>
{:else if items.length > 0}
  <div class="flex flex-col gap-3">
    <div class="flex justify-end">
      <Button variant="ghost" size="sm" disabled={archive.loading} onclick={clearAll}>
        {reader_threads_clear_all(undefined, msg)}
      </Button>
    </div>
    <TooltipProvider delayDuration={300}>
    <ul class="divide-y divide-border overflow-hidden rounded-card border border-border">
      {#each items as thread (thread.id)}
        <li class="flex items-center gap-3 px-4 py-3 transition-colors hover:bg-surface-hover sm:px-6">
          <button type="button" class="min-w-0 flex-1 text-start" onclick={() => resumeThread(thread, ctx)}>
            <span class="block truncate text-sm font-medium text-foreground">
              {quranData?.surahByNum(thread.surah)?.name ?? `Surah ${thread.surah}`}
              <span class="font-normal text-muted-foreground">{thread.surah}:{thread.ayah}</span>
            </span>
            <span class="text-xs text-muted-foreground">{timeAgo(thread.updatedAt, locale)}</span>
          </button>
          <Tag tone={thread.endReason === "completed" ? "brand" : undefined}>{status(thread)}</Tag>
          <DropdownMenu.Root>
            <Tooltip>
              <TooltipTrigger>
                {#snippet child({ props: tooltipProps })}
                  <DropdownMenu.Trigger>
                    {#snippet child({ props: menuProps })}
                      <button
                        type="button"
                        {...mergeProps(tooltipProps, menuProps)}
                        class="inline-flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-control text-foreground-secondary transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                        aria-label={reader_threads_delete(undefined, msg)}
                      >
                        <Icon name="dots" size={16} />
                      </button>
                    {/snippet}
                  </DropdownMenu.Trigger>
                {/snippet}
              </TooltipTrigger>
              <TooltipContent>{reader_threads_delete(undefined, msg)}</TooltipContent>
            </Tooltip>
            <DropdownMenu.Content align="end" sideOffset={4}>
              <DropdownMenu.Group>
                <DropdownMenu.Item variant="destructive" onSelect={() => sessions.remove(thread.id)}>
                  {reader_threads_delete(undefined, msg)}
                </DropdownMenu.Item>
              </DropdownMenu.Group>
            </DropdownMenu.Content>
          </DropdownMenu.Root>
        </li>
      {/each}
    </ul>
    </TooltipProvider>
    {#if canShowMore}
      <div>
        <Button variant="secondary" size="sm" disabled={archive.loading} onclick={showMore}>
          {reader_threads_show_more(undefined, msg)}
        </Button>
      </div>
    {/if}
  </div>
{/if}
