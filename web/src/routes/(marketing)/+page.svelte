<script lang="ts">
  import { page } from "$app/state";
  import { Bismillah, Container } from "#lib/components/index.js";
  import { IndexTabs, type IndexTab } from "#lib/components/nav/index.js";
  import { SearchTrigger } from "#lib/components/search/index.js";
  import { resolveLandingCopy } from "#lib/i18n/landing-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import MarketingSeo from "./_components/MarketingSeo.svelte";
  import LandingCards from "#lib/home/LandingCards.svelte";
  import { surahPathFor } from "#lib/data/quran.js";
  import { readerHrefFor, yoursPageHref } from "#lib/i18n/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import type { LandingHue } from "#lib/i18n/marketing-copy.js";

  let { data } = $props();

  const arabicCtx = { kind: "arabic" } as const;
  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const landing = $derived(resolveLandingCopy(locale));
  const indexTabs: readonly IndexTab[] = $derived([
    { id: "surah", label: landing.indexSurahs, href: publicHref(readerHrefFor(locale, "/surah")) },
    { id: "juz", label: landing.indexJuz, href: publicHref(readerHrefFor(locale, "/juz")) },
    { id: "pages", label: landing.indexPages, href: publicHref(readerHrefFor(locale, "/pages")) },
    { id: "yours", label: landing.indexYours, href: publicHref(yoursPageHref()) },
  ]);

  const HUE_EDGE = {
    1: "var(--hue-1)",
    2: "var(--hue-2)",
    3: "var(--hue-3)",
    4: "var(--hue-4)",
    5: "var(--hue-5)",
    6: "var(--hue-6)",
    7: "var(--hue-7)",
    8: "var(--hue-8)",
  } as const satisfies Record<LandingHue, string>;
  const HUE_DIM = {
    1: "color-mix(in oklab, var(--hue-1) 30%, transparent)",
    2: "color-mix(in oklab, var(--hue-2) 30%, transparent)",
    3: "color-mix(in oklab, var(--hue-3) 30%, transparent)",
    4: "color-mix(in oklab, var(--hue-4) 30%, transparent)",
    5: "color-mix(in oklab, var(--hue-5) 30%, transparent)",
    6: "color-mix(in oklab, var(--hue-6) 30%, transparent)",
    7: "color-mix(in oklab, var(--hue-7) 30%, transparent)",
    8: "color-mix(in oklab, var(--hue-8) 30%, transparent)",
  } as const satisfies Record<LandingHue, string>;

  function hueAt(position: number): LandingHue {
    // SAFETY: position % 8 is 0–7 for any integer, so +1 is exactly the 1–8 hue-slot union; the assertion only re-narrows the widened number.
    return ((position % 8) + 1) as LandingHue;
  }

  const OFTEN_OPENED = [1, 18, 36, 55, 67];

  let surahs = $derived(data.surahs ?? []);
  let oftenOpened = $derived(
    OFTEN_OPENED.map((num) => surahs.find((s) => s.num === num)).filter(
      (s): s is (typeof surahs)[number] => s !== undefined,
    ),
  );
</script>

<MarketingSeo {locale} />

<Container class="flex flex-col items-center py-12 md:py-16">
  <h1 class="sr-only">{landing.heroTitleFull}</h1>
  <Bismillah class="w-52 text-foreground sm:w-64" title={landing.bismillah} />
  <p class="mt-3 text-sm text-muted-foreground">{landing.bismillahMeaning}</p>
  <p
    lang="ar"
    dir="rtl"
    class="mt-6 font-arabic text-[24px] leading-[1.9] text-foreground sm:text-[30px]"
  >
    {landing.iqra}
  </p>
  <p class="mt-2 text-sm text-muted-foreground">{landing.iqraMeaning}</p>

  <SearchTrigger
    variant="pill"
    label={landing.searchLabel}
    text={landing.searchPlaceholder}
    class="mt-6 h-14 w-full max-w-[720px] grow-0 px-6 sm:h-16"
  />

  <div class="mt-4 flex flex-wrap items-center justify-center gap-2">
    <span class="me-1 text-sm text-muted-foreground">{landing.oftenOpened}</span>
    {#each oftenOpened as s (s.num)}
      <a
        data-session-origin="index"
        href={publicHref(readerHrefFor(locale, surahPathFor(arabicCtx, s)))}
        class="rounded-pill border border-border px-4 py-2 text-sm font-medium text-foreground-secondary transition-colors duration-150 hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
      >{#if locale === "ar"}<span lang="ar" dir="rtl" class="font-arabic">{s.arabic}</span>{:else}{s.name}{/if}</a
      >
    {/each}
  </div>

  <LandingCards />
</Container>

<Container id="surahs" class="scroll-mt-20 pb-16">
  <h2 class="sr-only">{landing.indexSurahs}</h2>
  <IndexTabs
    tabs={indexTabs}
    active="surah"
    label={landing.indexLabel}
    count={String(surahs.length)}
    class="mb-4"
  />

  <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
    {#each surahs as s, i (s.num)}
      {@const hue = hueAt(i)}
      <li>
        <a
          data-session-origin="index"
          href={publicHref(readerHrefFor(locale, surahPathFor(arabicCtx, s)))}
          class="group flex items-center gap-4 rounded-card border border-border p-4 transition-colors duration-150 hover:border-border-strong hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          <span
            class="flex size-10 flex-none items-center justify-center rounded-full border-2 text-body font-medium"
            style:border-color={HUE_EDGE[hue]}
            style:background={HUE_DIM[hue]}
            style:color={HUE_EDGE[hue]}
            >{s.num}</span
          >
          <span class="flex min-w-0 flex-1 flex-col gap-1">
            <span class="truncate text-base font-medium text-foreground">{s.name}</span>
            <span class="flex min-w-0 items-baseline justify-between gap-3">
              <span class="truncate text-sm text-muted-foreground">{s.meaning}</span>
              <span
                lang="ar"
                dir="rtl"
                class="shrink-0 font-arabic text-[22px] leading-[2.1] text-foreground-secondary transition-colors group-hover:text-foreground"
                >{s.arabic}</span
              >
            </span>
            <span class="truncate text-sm text-muted-foreground"
              >{landing.ayahCount(s.ayahCount)}</span
            >
          </span>
        </a>
      </li>
    {/each}
  </ul>
</Container>
