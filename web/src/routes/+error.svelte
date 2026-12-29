<script lang="ts">
  import { focusRing } from "@hmziqrs/brand-core/recipes";
  import NotFoundPage from "@hmziqrs/brand-svelte/blocks/content/not-found-page.svelte";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import { page } from "$app/state";
  import { Icon } from "#lib/components/index.js";
  import { Nav } from "#lib/components/nav/index.js";
  import { Footer } from "#lib/components/footer/index.js";
  import { SITE } from "#lib/config/site.js";
  import { marketingFooterLinks, resolveChromeCopy } from "#lib/i18n/chrome-copy.js";
  import { marketingHomeHref, marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { readerHrefFor, yoursPageHref } from "#lib/i18n/reader.js";
  import { cn } from "#lib/utils.js";

  let { status = 404, error }: { status?: number; error?: App.Error } = $props();

  const isNotFound = $derived(status === 404);
  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const chrome = $derived(resolveChromeCopy(locale));
  const homeHref = $derived(publicHref(marketingHomeHref(locale)));
  const surahIndexHref = $derived(publicHref(readerHrefFor(locale, "/surah")));
  const juzHref = $derived(publicHref(readerHrefFor(locale, "/juz")));
  const pagesHref = $derived(publicHref(readerHrefFor(locale, "/pages")));
  const yoursHref = publicHref(yoursPageHref());
  const searchHref = publicHref("/search");
  const footerLinks = $derived(marketingFooterLinks(locale));
  const year = new Date().getFullYear();

  const indexLinks = $derived([
    { label: chrome.index.surahs, href: surahIndexHref },
    { label: chrome.index.juz, href: juzHref },
    { label: chrome.index.pages, href: pagesHref },
    { label: chrome.index.yours, href: yoursHref },
  ]);

  function pageTitle(): string {
    if (isNotFound) return "Page not found";
    return `${status} — error`;
  }

  function errorBody(): string {
    if (isNotFound) {
      return `The page you're looking for isn't on ${SITE.domain}. It may have moved, or the link has a typo.`;
    }
    if (error?.message) return error.message;
    return "Unexpected error.";
  }

  function retry(): void {
    location.reload();
  }

  const notFoundData = $derived({
    title: "Page not found",
    lede: errorBody(),
    status: String(status),
    host: SITE.domain,
    home: { label: "Back to home", href: homeHref },
    docs: { label: chrome.index.surahs, href: surahIndexHref },
    next: {
      title: "Keep reading",
      pages: [
        {
          title: chrome.index.surahs,
          dek: "All 114 surahs",
          meta: "Surah",
          href: surahIndexHref,
        },
        {
          title: chrome.index.juz,
          dek: "All 30 parts",
          meta: "Juz",
          href: juzHref,
        },
        {
          title: chrome.index.pages,
          dek: "All 604 mushaf pages",
          meta: "Pages",
          href: pagesHref,
        },
        {
          title: "Search",
          dek: "Words, phrases, references",
          meta: "Search",
          href: searchHref,
        },
      ],
    },
  });
</script>

<svelte:head>
  <title>{pageTitle()} · {SITE.name}</title>
  <meta name="robots" content="noindex" />
  <meta name="description" content={`This page does not exist on ${SITE.domain}.`} />
</svelte:head>

<div
  lang={locale}
  dir={chrome.direction}
  data-marketing-root
  class="flex min-h-screen flex-col bg-background text-foreground"
>
  <a
    href="#main"
    data-slot="skip-link"
    class={cn(
      "sr-only rounded-control border bg-background text-sm text-foreground focus-visible:not-sr-only focus-visible:absolute focus-visible:start-2 focus-visible:top-2 focus-visible:z-101 focus-visible:m-0",
      focusRing,
    )}><span class="block px-3 py-2">{chrome.skipToContent}</span></a
  >
  <Nav
    copy={chrome.nav}
    brandCopy={chrome.brand}
    brandHomeHref={marketingHomeHref(locale)}
    {indexLinks}
    direction={chrome.direction}
  />
  <main id="main" tabindex="-1" class="flex-1 pt-(--nav-h)">
    {#if isNotFound}
      <NotFoundPage data={notFoundData} art="dots" seed="easyquran-404" />
    {:else}
      <div
        class="mx-auto flex min-h-[60vh] max-w-2xl flex-col items-center justify-center gap-4 px-6 py-24 text-center"
      >
        <span class="text-sm text-muted-foreground">{status}</span>
        <h1 class="text-headline text-foreground">Something went wrong</h1>
        <p class="max-w-md text-body text-muted-foreground">{errorBody()}</p>
        <div class="flex flex-wrap items-center justify-center gap-3">
          <Button onclick={retry} variant="secondary">Try again</Button>
          <Button href={homeHref}>Back to {SITE.name} <Icon name="arrow-right" size={16} /></Button>
        </div>
      </div>
    {/if}
  </main>
  <Footer {year} copy={chrome.footer} links={footerLinks} homeHref={marketingHomeHref(locale)} />
</div>

<style>
  /* why: root layout's skip link is a sibling of [data-marketing-root], not a direct child of body. */
  :global(a[href="#main"]:has(~ [data-marketing-root])) {
    display: none;
  }
</style>
