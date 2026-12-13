<script lang="ts">
  import { Seo, Icon } from "#lib/components/index.js";
  import { hizbPathFor, juzPathFor, resumeCtxFor } from "#lib/data/quran.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import { readerCanonicalEntryPath } from "#lib/i18n/seo.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import ReaderShell from "../_reader/ReaderShell.svelte";
  import IndexTabs from "../_reader/IndexTabs.svelte";
  import { reader } from "#lib/stores/reader.svelte.js";
  import type { JuzBound, JuzSajdaRef } from "./+page";

  let { data } = $props();

  const ctx = $derived(resumeCtxFor(reader.lastRead, { kind: "arabic" }));
  const copy = getReaderUiCopy();

  const seoTitle = $derived(copy.seo.juzIndexTitle);
  const seoDescription = $derived(copy.seo.juzIndexDescription);

  function juzHref(n: number): `/${string}` {
    return readerHrefFor(copy.locale, juzPathFor(ctx, n));
  }

  function hizbHref(n: number): `/${string}` {
    return readerHrefFor(copy.locale, hizbPathFor(ctx, n));
  }

  function boundLabel(bound: JuzBound): string {
    return `${bound.surahName} ${bound.key}`;
  }

  function sajdaLabel(count: number): string {
    if (count === 1) return copy.index.sajda;
    return copy.index.sajdaCount(count);
  }

  function sajdaTitle(refs: readonly JuzSajdaRef[]): string {
    return refs.map((ref) => `${ref.surah}:${ref.ayah}`).join(", ");
  }
</script>

<Seo
  path={readerCanonicalEntryPath("juz-index")}
  title={seoTitle}
  description={seoDescription}
  includeTextVariants={false}
/>

<ReaderShell textTools={false}>
  {#snippet header()}
    <h1 class="sr-only">{copy.index.juzTitle}</h1>
    <IndexTabs active="juz" count={copy.range.juzCount(data.ajzur.length)} />
  {/snippet}

  <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
    {#each data.ajzur as juz (juz.index)}
      <li
        class="flex flex-col overflow-hidden rounded-card ring-1 ring-foreground/10 transition-shadow hover:ring-primary/50"
      >
        <a
          data-session-origin="index"
          href={publicHref(juzHref(juz.index))}
          data-sveltekit-preload-data="hover"
          class="group flex flex-1 flex-col gap-4 p-6 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus-ring"
        >
          <div class="flex items-center justify-between gap-3">
            <span
              class="flex size-9 shrink-0 items-center justify-center rounded-control bg-brand/10 text-sm font-medium text-brand-ink tabular-nums dark:bg-brand/20"
            >
              {juz.index}
            </span>
            {#if juz.sajdas.length > 0}
              <span
                class="inline-flex shrink-0 items-center gap-1 rounded-pill bg-brand/10 px-2 py-1 text-xs font-medium text-brand-ink dark:bg-brand/20"
                title={sajdaTitle(juz.sajdas)}
              >
                <Icon name="moon" size={11} />
                {sajdaLabel(juz.sajdas.length)}
              </span>
            {:else}
              <Icon
                name="arrow-right"
                size={16}
                class="text-muted-foreground transition-colors group-hover:text-foreground rtl:-scale-x-100"
              />
            {/if}
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-lg font-medium text-foreground">
              {copy.range.item("juz", juz.index)}
            </span>
            <span class="truncate text-sm text-muted-foreground">
              {boundLabel(juz.first)} – {boundLabel(juz.last)}
            </span>
          </div>
        </a>

        <div class="grid grid-cols-2 border-t border-foreground/10">
          {#each juz.hizbs as hizb, hi (hizb.index)}
            <a
              data-session-origin="index"
              href={publicHref(hizbHref(hizb.index))}
              data-sveltekit-preload-data="hover"
              class={[
                "flex items-center justify-between gap-2 px-4 py-3 text-sm transition-colors hover:bg-foreground/5 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus-ring",
                hi > 0 && "border-s border-foreground/10",
              ]}
            >
              <span class="font-medium text-foreground-secondary">
                {copy.range.item("hizb", hizb.index)}
              </span>
              <span class="text-xs text-muted-foreground tabular-nums">{hizb.first}</span>
            </a>
          {/each}
        </div>
      </li>
    {/each}
  </ul>
</ReaderShell>
