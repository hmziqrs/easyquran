<script lang="ts">
  import { page } from "$app/state";
  import { Bismillah } from "#lib/components/index.js";
  import Caustic from "#lib/components/brand/Caustic.svelte";
  import { SearchTrigger } from "#lib/components/search/index.js";
  import { surahPathFor } from "#lib/data/quran.js";
  import { resolveLandingCopy } from "#lib/i18n/landing-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import type { OftenOpenedSurah } from "#src/routes/(marketing)/often-opened.js";

  let { oftenOpened }: { oftenOpened: readonly OftenOpenedSurah[] } = $props();

  const arabicCtx = { kind: "arabic" } as const;
  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const landing = $derived(resolveLandingCopy(locale));
</script>

<section
  data-water
  data-palette="sacred"
  data-mode="dark"
  class="dark mb-12 relative isolate flex min-h-svh flex-col overflow-hidden">
  <Caustic />
  <div aria-hidden="true" class="calm pointer-events-none absolute inset-0"></div>

  <div
    class="pointer-events-none relative flex flex-1 flex-col items-center justify-center px-6 pt-24 pb-32 text-center text-foreground *:pointer-events-auto"
  >
    <h1 class="sr-only">{landing.heroTitleFull}</h1>
    <Bismillah class="w-64 sm:w-96" title={landing.bismillah} />
    <p lang="en" dir="ltr" class="mt-4 text-sm font-medium">{landing.bismillahMeaning}</p>
    <p
      lang="ar"
      dir="rtl"
      class="mt-12 ayah text-headline sm:text-display-xl"
      style="font-family: var(--font-arabic)"
    >
      {landing.iqra}
    </p>
    <p lang="en" dir="ltr" class="mt-4 text-body-l font-medium">{landing.iqraMeaning}</p>

    <SearchTrigger
      variant="pill"
      label={landing.searchLabel}
      text={landing.searchPlaceholder}
      class="frost frost-ink mt-12 h-14 w-full max-w-2xl grow-0 border-foreground/20 px-6 hover:border-foreground/40 sm:h-16"
    />

    <div class="mt-6 flex flex-wrap items-center justify-center gap-2">
      <span class="me-1 text-sm font-medium">{landing.oftenOpened}</span>
      {#each oftenOpened as s (s.num)}
        <a
          data-session-origin="index"
          href={publicHref(readerHrefFor(locale, surahPathFor(arabicCtx, s)))}
          class="frost rounded-pill border border-foreground/20 px-4 py-2 text-sm font-medium text-foreground transition-colors duration-150 hover:border-foreground/40 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >{#if locale === "ar"}<span lang="ar" dir="rtl" style="font-family: var(--font-arabic)">{s.arabic}</span>{:else}{s.name}{/if}</a
        >
      {/each}
    </div>
  </div>
</section>

<style>
  .ayah {
    line-height: 1.5;
  }

  .calm {
    background: radial-gradient(
      ellipse 60% 55% at 50% 48%,
      color-mix(in oklab, var(--background) 62%, transparent),
      transparent
    );
  }
</style>
