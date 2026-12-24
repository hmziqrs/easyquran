<script lang="ts">
  import { onMount } from "svelte";
  import { uniqBy } from "es-toolkit";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";

  import { Container, Icon } from "#lib/components/index.js";
  import { loadQuranData, peekQuranData } from "#lib/data/quran-data-client.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import { surahRouteContext } from "#lib/data/quran.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import {
    reader_index_yours_title,
    reader_threads_title,
    reader_threads_verse_of,
  } from "#lib/i18n/m/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { yoursPageHref } from "#lib/i18n/reader.js";
  import { timeAgo } from "#lib/i18n/relative-time.js";
  import { openVerseAt, resumeThread } from "#lib/reader/resume.js";
  import type { ReadingThread } from "#lib/sessions/schema.js";
  import { sessions } from "#lib/sessions/store.svelte.js";
  import { reader } from "#lib/stores/reader.svelte.js";

  const LIMIT = 3;
  const ARABIC_CTX = surahRouteContext("uthmani");

  const locale = appLocale();
  const msgOptions = { locale };

  let mounted = $state(false);
  let quranData = $state<QuranData | undefined>(peekQuranData());

  onMount(() => {
    mounted = true;
    reader.hydrate();
    if (peekQuranData() === undefined) {
      void loadQuranData().then(
        (data) => {
          quranData = data;
        },
        () => undefined,
      );
    }
  });

  const threads = $derived(mounted ? uniqBy(sessions.open, (thread) => thread.scope).slice(0, LIMIT) : []);
  const fallbackLastRead = $derived(mounted && threads.length === 0 ? reader.lastRead : null);
  const title = $derived(reader_threads_title(undefined, msgOptions));

  function surahInfo(num: number) {
    return quranData?.surahByNum(num);
  }

  function openThread(thread: ReadingThread): void {
    void resumeThread(thread, ARABIC_CTX);
  }

  function openLastRead(): void {
    const last = fallbackLastRead;
    if (!last) return;
    void openVerseAt(last.num, last.n, last.sourceId, ARABIC_CTX);
  }
</script>

{#if mounted && (threads.length > 0 || fallbackLastRead !== null)}
  <Container class="pb-12">
    <section aria-label={title} class="flex flex-col gap-4">
      <div class="flex items-baseline justify-between gap-4">
        <h2 class="text-sm font-medium text-muted-foreground">{title}</h2>
        <a
          href={publicHref(yoursPageHref())}
          data-sveltekit-preload-data="hover"
          class="text-sm text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          {reader_index_yours_title(undefined, msgOptions)}
        </a>
      </div>

      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {#each threads as thread (thread.id)}
          {const surah = $derived(surahInfo(thread.surah))}
          {const total = $derived(surah?.ayahCount ?? 0)}
          {const pct = $derived(total > 0 ? Math.min(100, Math.round((thread.ayah / total) * 100)) : 0)}
          <button
            type="button"
            onclick={() => openThread(thread)}
            class="group text-start focus-visible:outline-none"
          >
            <OutlineCard class="h-full justify-between gap-4 transition-shadow group-hover:ring-primary/50 group-focus-visible:ring-2 group-focus-visible:ring-ring">
              <div class="flex items-start justify-between gap-3">
                <div class="min-w-0 flex-1">
                  <p class="truncate text-lg font-medium text-foreground">
                    {surah?.name ?? `Surah ${thread.surah}`}
                  </p>
                  <p class="text-sm text-muted-foreground">
                    {#if total > 0}
                      {reader_threads_verse_of({ ayah: thread.ayah, total }, msgOptions)}
                    {:else}
                      {thread.surah}:{thread.ayah}
                    {/if}
                  </p>
                </div>
                {#if surah?.arabic}
                  <span
                    lang="ar"
                    dir="rtl"
                    class="shrink-0 text-xl text-foreground-secondary"
                    style="font-family:var(--font-arabic);line-height:1.8"
                    >{surah.arabic}</span
                  >
                {:else}
                  <Icon
                    name="arrow-right"
                    size={16}
                    class="shrink-0 text-muted-foreground transition-colors group-hover:text-foreground"
                  />
                {/if}
              </div>

              <div class="flex flex-col gap-2">
                {#if total > 0}
                  <div class="h-px w-full overflow-hidden rounded-pill bg-border">
                    <div class="h-full bg-primary" style:width="{pct}%"></div>
                  </div>
                {/if}
                <div class="flex items-center justify-between gap-2 text-xs text-muted-foreground">
                  <span>{timeAgo(thread.updatedAt, locale)}</span>
                  <Icon
                    name="arrow-right"
                    size={14}
                    class="transition-colors group-hover:text-foreground"
                  />
                </div>
              </div>
            </OutlineCard>
          </button>
        {/each}

        {#if fallbackLastRead !== null}
          {const surah = $derived(surahInfo(fallbackLastRead.num))}
          {const total = $derived(surah?.ayahCount ?? 0)}
          {const pct = $derived(total > 0 ? Math.min(100, Math.round((fallbackLastRead.n / total) * 100)) : 0)}
          <button
            type="button"
            onclick={openLastRead}
            class="group text-start focus-visible:outline-none"
          >
            <OutlineCard class="h-full justify-between gap-4 transition-shadow group-hover:ring-primary/50 group-focus-visible:ring-2 group-focus-visible:ring-ring">
              <div class="flex items-start justify-between gap-3">
                <div class="min-w-0 flex-1">
                  <p class="truncate text-lg font-medium text-foreground">
                    {surah?.name ?? `Surah ${fallbackLastRead.num}`}
                  </p>
                  <p class="text-sm text-muted-foreground">
                    {#if total > 0}
                      {reader_threads_verse_of({ ayah: fallbackLastRead.n, total }, msgOptions)}
                    {:else}
                      {fallbackLastRead.num}:{fallbackLastRead.n}
                    {/if}
                  </p>
                </div>
                {#if surah?.arabic}
                  <span
                    lang="ar"
                    dir="rtl"
                    class="shrink-0 text-xl text-foreground-secondary"
                    style="font-family:var(--font-arabic);line-height:1.8"
                    >{surah.arabic}</span
                  >
                {/if}
              </div>

              {#if total > 0}
                <div class="h-px w-full overflow-hidden rounded-pill bg-border">
                  <div class="h-full bg-primary" style:width="{pct}%"></div>
                </div>
              {/if}
            </OutlineCard>
          </button>
        {/if}
      </div>
    </section>
  </Container>
{/if}
