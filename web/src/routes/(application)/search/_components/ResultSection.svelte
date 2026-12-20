<script lang="ts">
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import type { QuranData } from "#lib/data/quran-data.js";
  import type { SearchCopy } from "#lib/i18n/search-copy.js";
  import { peekTranslationName } from "#lib/quran/catalogue.js";
  import { MAX_OFFSET } from "#lib/quran/search/normalize.js";
  import { Skeleton } from "#lib/components/ui/skeleton/index.js";

  import AyahResult from "./AyahResult.svelte";
  import type { SectionHit, SectionState } from "#lib/search/page/types.js";

  let {
    section,
    copy,
    quranData,
    onRetry,
    onLoadMore,
  }: {
    section: SectionState;
    copy: SearchCopy;
    quranData: QuranData | null;
    onRetry: (sectionId: string) => void;
    onLoadMore: (sectionId: string) => void;
  } = $props();

  const heading = $derived(
    section.kind === "arabic" ? copy.sectionQuran : (peekTranslationName(section.id) ?? section.id),
  );
  const canLoadMore = $derived(
    section.phase === "done" && section.offset < MAX_OFFSET && section.offset < section.total,
  );

  const keyFor = (hit: SectionHit): string => `${hit.surah}:${hit.ayah}`;
</script>

<section aria-label={heading} class="flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-3">
    <h2 class="text-lg font-medium text-foreground">{heading}</h2>
    {#if section.phase === "done" || section.phase === "more"}
      <Tag>{copy.count(section.total)}</Tag>
    {/if}
  </div>

  {#if section.phase === "gated"}
    <Notice tone="info" title={copy.arabicOnlyNote} />
  {:else if section.phase === "loading"}
    <div class="flex flex-col gap-3 py-2" aria-hidden="true">
      <Skeleton class="h-12 w-full rounded-card" />
      <Skeleton class="h-12 w-full rounded-card" />
      <Skeleton class="h-12 w-full rounded-card" />
    </div>
  {:else if section.phase === "error"}
    <div class="flex flex-col gap-3">
      <Notice tone="destructive" title={copy.errorSection} role="alert" />
      <button
        type="button"
        onclick={() => onRetry(section.id)}
        class="inline-flex h-9 w-fit items-center rounded-control border border-border px-4 text-sm font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground"
      >
        {copy.retry}
      </button>
    </div>
  {:else if section.hits.length === 0}
    <OutlineCard>
      <p class="text-sm text-muted-foreground">{copy.noResults}</p>
    </OutlineCard>
  {:else}
    <div class="divide-y divide-border overflow-hidden rounded-card border border-border">
      {#each section.hits as hit (keyFor(hit))}
        <AyahResult {hit} {section} {quranData} />
      {/each}
    </div>
    {#if section.phase === "more"}
      <p class="text-sm text-muted-foreground">{copy.loadingMore}</p>
    {:else if canLoadMore}
      <button
        type="button"
        onclick={() => onLoadMore(section.id)}
        class="inline-flex h-9 w-fit items-center rounded-control border border-border px-4 text-sm font-medium text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground"
      >
        {copy.loadMore}
      </button>
    {/if}
  {/if}
</section>
