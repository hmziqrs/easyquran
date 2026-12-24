<script lang="ts">
  import IconTile from "@hmziqrs/brand-svelte/components/icon-tile.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import { page } from "$app/state";
  import { Bismillah, Container, Icon } from "#lib/components/index.js";
  import type { IconName } from "#lib/components/icon/icons.js";
  import { SearchTrigger } from "#lib/components/search/index.js";
  import { surahPathFor } from "#lib/data/quran.js";
  import LandingCards from "#lib/home/LandingCards.svelte";
  import LandingRecent from "#lib/home/LandingRecent.svelte";
  import { resolveLandingCopy } from "#lib/i18n/landing-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { bookmarksPageHref, readerHrefFor, yoursPageHref } from "#lib/i18n/reader.js";
  import MarketingSeo from "./_components/MarketingSeo.svelte";

  let { data } = $props();

  const arabicCtx = { kind: "arabic" } as const;
  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const landing = $derived(resolveLandingCopy(locale));
  const oftenOpened = $derived(data.oftenOpened ?? []);

  interface ExploreCard {
    readonly id: string;
    readonly title: string;
    readonly arabic: string;
    readonly description: string;
    readonly href: string;
    readonly icon: IconName;
  }

  const exploreCards: readonly ExploreCard[] = $derived([
    {
      id: "surahs",
      title: landing.indexSurahs,
      arabic: "السور",
      description: landing.cardSurahsDesc,
      href: publicHref(readerHrefFor(locale, "/surah")),
      icon: "book",
    },
    {
      id: "juz",
      title: landing.indexJuz,
      arabic: "الأجزاء",
      description: landing.cardJuzDesc,
      href: publicHref(readerHrefFor(locale, "/juz")),
      icon: "rows",
    },
    {
      id: "pages",
      title: landing.indexPages,
      arabic: "الصفحات",
      description: landing.cardPagesDesc,
      href: publicHref(readerHrefFor(locale, "/pages")),
      icon: "page",
    },
    {
      id: "azkar",
      title: landing.cardAzkarTitle,
      arabic: "الأذكار",
      description: landing.cardAzkarDesc,
      href: publicHref(readerHrefFor(locale, "/azkar")),
      icon: "sun",
    },
    {
      id: "bookmarks",
      title: landing.cardBookmarksTitle,
      arabic: "المحفوظات",
      description: landing.cardBookmarksDesc,
      href: publicHref(bookmarksPageHref()),
      icon: "bookmark",
    },
    {
      id: "yours",
      title: landing.indexYours,
      arabic: "مساحتك",
      description: landing.cardYoursDesc,
      href: publicHref(yoursPageHref()),
      icon: "user",
    },
  ]);
</script>

<MarketingSeo {locale} />

<Container class="flex flex-col items-center py-12 md:py-16">
  <h1 class="sr-only">{landing.heroTitleFull}</h1>
  <Bismillah class="w-52 text-foreground sm:w-64" title={landing.bismillah} />
  <p class="mt-3 text-sm text-muted-foreground">{landing.bismillahMeaning}</p>
  <p
    lang="ar"
    dir="rtl"
    class="mt-6 text-section text-foreground sm:text-headline"
    style="font-family: var(--font-arabic)"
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
      >{#if locale === "ar"}<span lang="ar" dir="rtl" style="font-family: var(--font-arabic)">{s.arabic}</span>{:else}{s.name}{/if}</a
      >
    {/each}
  </div>
</Container>

<LandingRecent />

<LandingCards />

<Container class="pb-16">
  <section id="surahs" aria-label={landing.indexLabel} class="flex flex-col gap-4">
    <h2 class="text-sm font-medium text-muted-foreground">{landing.indexLabel}</h2>
    <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
      {#each exploreCards as card (card.id)}
        <li>
          <OutlineCard href={card.href} class="group h-full gap-4" data-sveltekit-preload-data="hover">
            <div class="flex items-center justify-between gap-3">
              <IconTile tone="brand">
                <Icon name={card.icon} size={18} />
              </IconTile>
              {#if locale !== "ar"}
                <span
                  lang="ar"
                  dir="rtl"
                  class="text-xl text-muted-foreground transition-colors group-hover:text-foreground"
                  style="font-family: var(--font-arabic)"
                  >{card.arabic}</span
                >
              {:else}
                <Icon
                  name="arrow-right"
                  size={16}
                  class="text-muted-foreground transition-colors group-hover:text-foreground"
                />
              {/if}
            </div>
            <div class="flex flex-col gap-1">
              <h3 class="text-lg font-medium text-foreground">{card.title}</h3>
              <p class="text-body text-muted-foreground">{card.description}</p>
            </div>
          </OutlineCard>
        </li>
      {/each}
    </ul>
  </section>
</Container>
