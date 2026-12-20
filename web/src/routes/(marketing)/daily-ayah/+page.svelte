<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { Page, PageHeader, Seo } from "#lib/components/index.js";
  import { resumeCtxFor, surahAyahPathFor, type SurahRouteContext } from "#lib/data/quran.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import {
    daily_ayah_date,
    daily_ayah_description,
    daily_ayah_heading,
    daily_ayah_intro,
    daily_ayah_open,
    daily_ayah_title,
    daily_ayah_unavailable,
  } from "#lib/i18n/m/daily.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import { reader } from "#lib/stores/reader.svelte.js";

  let { data } = $props();

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const options = $derived({ locale });
  const ARABIC: SurahRouteContext = { kind: "arabic" };

  onMount(() => {
    reader.hydrate();
  });

  const readCtx = $derived(resumeCtxFor(reader.lastRead, ARABIC));
  const readHref = $derived.by(() => {
    const daily = data.daily;
    if (!daily) return null;
    const surah = { slug: daily.slug, num: daily.surah };
    return publicHref(readerHrefFor(locale, surahAyahPathFor(readCtx, surah, daily.ayah)));
  });
</script>

<Seo
  path="/daily-ayah"
  schemaSubtype="WebPage"
  title={daily_ayah_title(undefined, options)}
  description={daily_ayah_description(undefined, options)}
  inLanguage={locale}
  includeTextVariants={false}
  includePlainVariant={false}
/>

<Page>
  <PageHeader
    title={daily_ayah_heading(undefined, options)}
    lede={daily_ayah_intro(undefined, options)}
  />

  {#if data.daily}
    <figure class="flex flex-col gap-6 rounded-card border border-border p-6 md:p-8">
      <p dir="rtl" lang="ar" class="text-section text-quran-foreground md:text-headline" style="font-family: var(--font-quran)">
        {data.daily.text}
      </p>
      <figcaption
        class="flex flex-wrap items-center justify-between gap-3 text-body text-foreground-secondary"
      >
        <span>{data.daily.name} {data.daily.surah}:{data.daily.ayah}</span>
        <span>{daily_ayah_date({ date: data.date }, options)}</span>
      </figcaption>
    </figure>
    {#if readHref}
      <a
        href={readHref}
        class="self-start text-foreground underline underline-offset-2 transition-colors hover:text-primary"
      >
        {daily_ayah_open(undefined, options)}
      </a>
    {/if}
  {:else}
    <p role="status" class="text-body text-foreground-secondary">
      {daily_ayah_unavailable(undefined, options)}
    </p>
  {/if}
</Page>
