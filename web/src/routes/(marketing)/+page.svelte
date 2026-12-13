<script lang="ts">
  import { page } from "$app/state";
  import { Bismillah, Container } from "#lib/components/index.js";
  import { SearchTrigger } from "#lib/components/search/index.js";
  import { resolveLandingCopy } from "#lib/i18n/landing-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import MarketingSeo from "./_components/MarketingSeo.svelte";
  import LandingCards from "#lib/home/LandingCards.svelte";
  import { surahPathFor } from "#lib/data/quran.js";
  import { readerHrefFor, yoursPageHref } from "#lib/i18n/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import type { LandingHue } from "#lib/i18n/marketing-copy.js";

  /**
   * The home page is the index, not a pitch: bismillah, one search affordance,
   * a few shortcuts and every surah. It shares the header's frame (Container:
   * 1200px, 24px gutter) so the logo, the search and the first card line up.
   * The hero search is the shared SearchTrigger pill — clicking it opens the
   * global command palette, so this page itself registers no hotkeys and owns
   * no query state.
   */
  let { data } = $props();

  const arabicCtx = { kind: "arabic" } as const;
  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const landing = $derived(resolveLandingCopy(locale));
  // The sibling indexes. The surah index is this page, so it is the current tab.
  const indexLinks = $derived([
    { label: landing.indexJuz, href: publicHref(readerHrefFor(locale, "/juz")) },
    { label: landing.indexPages, href: publicHref(readerHrefFor(locale, "/pages")) },
    { label: landing.indexYours, href: publicHref(yoursPageHref()) },
  ]);

  /* Hue slots resolve through the palette tokens (§61 — no colour literals),
     cycled by position like the app's surah index. */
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

  /* The five surahs readers open most. */
  const OFTEN_OPENED = [1, 18, 36, 55, 67];

  // Route data can lack `surahs` for one render (dev hot swap keeps the old load
  // output; the SW's stale-while-revalidate __data cache can serve a pre-rebuild
  // payload). Degrade to an empty index instead of crashing hydration.
  let surahs = $derived(data.surahs ?? []);
  let oftenOpened = $derived(
    OFTEN_OPENED.map((num) => surahs.find((s) => s.num === num)).filter(
      (s): s is (typeof surahs)[number] => s !== undefined,
    ),
  );
</script>

<MarketingSeo {locale} />

<Container class="flex flex-col items-center pt-10 pb-10 sm:pt-14 md:pt-16">
  <h1 class="sr-only">{landing.heroTitleFull}</h1>
  <Bismillah class="w-52 text-foreground sm:w-64" title={landing.bismillah} />
  <p class="mt-3 text-caption text-muted-foreground">{landing.bismillahMeaning}</p>
  <p
    lang="ar"
    dir="rtl"
    class="mt-7 font-arabic text-[24px] leading-[1.9] text-foreground sm:text-[30px]"
  >
    {landing.iqra}
  </p>
  <p class="mt-2 text-caption text-muted-foreground">{landing.iqraMeaning}</p>

  <!-- The hero search opens the global command palette (SearchTrigger owns the
       open + preload-on-intent wiring); the example queries are the visible
       hint, the label stays the accessible name. -->
  <SearchTrigger
    variant="pill"
    label={landing.searchLabel}
    text={landing.searchPlaceholder}
    class="mt-6 h-14 w-full max-w-[720px] grow-0 px-5 sm:h-16 sm:px-6"
  />

  <div class="mt-4 flex flex-wrap items-center justify-center gap-2">
    <span class="me-1 text-caption text-muted-foreground">{landing.oftenOpened}</span>
    {#each oftenOpened as s (s.num)}
      <a
        data-session-origin="index"
        href={publicHref(readerHrefFor(locale, surahPathFor(arabicCtx, s)))}
        class="rounded-pill border border-border px-3.5 py-1.5 text-[14px] font-medium text-foreground-secondary transition-colors duration-150 hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
      >{#if locale === "ar"}<span lang="ar" dir="rtl" class="font-arabic">{s.arabic}</span>{:else}{s.name}{/if}</a
      >
    {/each}
  </div>

  <!-- Personal widget cards (client-only island): hidden in the prerendered
       HTML, appears only once the device's card store proves non-empty. -->
  <LandingCards />
</Container>

<Container id="surahs" class="scroll-mt-20 pb-16">
  <!-- Tab row: this page is the surah index, so "Surahs" is the current tab and
       the sibling indexes are plain links — the only way to Juz/Pages on phones,
       where the header hides its index links. -->
  <div
    class="mb-4 flex items-end gap-1 overflow-x-auto overflow-y-hidden border-b border-border [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
  >
    <h2
      class="-mb-px inline-flex h-11 flex-none items-center border-b-2 border-foreground px-3 text-[15px] font-medium text-foreground"
    >{landing.indexSurahs}</h2>
    <nav aria-label={landing.indexLabel} class="flex flex-none items-end gap-1">
      {#each indexLinks as link (link.href)}
        <a
          href={link.href}
          data-sveltekit-preload-data="hover"
          class="-mb-px inline-flex h-11 items-center border-b-2 border-transparent px-3 text-[15px] font-medium text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus-ring"
        >{link.label}</a>
      {/each}
    </nav>
    <span class="ms-auto flex h-11 flex-none items-center px-1 text-caption text-muted-foreground"
      >{surahs.length}</span
    >
  </div>

  <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
    {#each surahs as s, i (s.num)}
      {@const hue = hueAt(i)}
      <li>
        <a
          data-session-origin="index"
          href={publicHref(readerHrefFor(locale, surahPathFor(arabicCtx, s)))}
          class="group flex items-center gap-3.5 rounded-md border border-border p-4 transition-colors duration-150 hover:border-border-strong hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          <span
            class="flex size-10 flex-none items-center justify-center rounded-full border-2 text-[15px] font-medium"
            style:border-color={HUE_EDGE[hue]}
            style:background={HUE_DIM[hue]}
            style:color={HUE_EDGE[hue]}
            >{s.num}</span
          >
          <span class="flex min-w-0 flex-1 flex-col gap-0.5">
            <span class="truncate text-[16px] font-medium leading-tight tracking-[-0.01em] text-foreground"
              >{s.name}</span
            >
            <span class="flex min-w-0 items-baseline justify-between gap-3">
              <span class="truncate text-caption leading-none text-muted-foreground">{s.meaning}</span>
              <!-- line-height carries the harakat headroom: iOS renders this in
                   Scheherazade New (the bundled Amiri subset is latin-only), whose
                   diacritic ink rides far above the baseline — leading-none let it
                   paint over the name row on Safari. -->
              <span
                lang="ar"
                dir="rtl"
                class="shrink-0 font-arabic text-[22px] leading-[2.1] text-foreground-secondary transition-colors group-hover:text-foreground"
                >{s.arabic}</span
              >
            </span>
            <span class="truncate text-caption leading-none text-muted-foreground"
              >{landing.ayahCount(s.ayahCount)}</span
            >
          </span>
        </a>
      </li>
    {/each}
  </ul>
</Container>
