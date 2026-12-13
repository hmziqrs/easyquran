<script lang="ts">
  import { focusRing } from "@hmziqrs/brand-core/recipes";
  import { page } from "$app/state";
  import { Nav } from "#lib/components/nav/index.js";
  import { resolveChromeCopy } from "#lib/i18n/chrome-copy.js";
  import { marketingHomeHref, marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { readerHrefFor, yoursPageHref } from "#lib/i18n/reader.js";
  import { cn } from "#lib/utils.js";
  import MarketingFooter from "./_components/MarketingFooter.svelte";
  import MarketingTweaks from "./_components/MarketingTweaks.svelte";

  let { data, children } = $props();

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const chrome = $derived(resolveChromeCopy(locale));
  const indexLinks = $derived([
    { label: chrome.index.surahs, href: publicHref(readerHrefFor(locale, "/surah")) },
    { label: chrome.index.juz, href: publicHref(readerHrefFor(locale, "/juz")) },
    { label: chrome.index.pages, href: publicHref(readerHrefFor(locale, "/pages")) },
    { label: chrome.index.yours, href: publicHref(yoursPageHref()) },
  ]);
</script>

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
      "sr-only rounded-control border bg-background text-sm text-foreground focus-visible:not-sr-only focus-visible:absolute focus-visible:start-2 focus-visible:top-2 focus-visible:z-[101] focus-visible:m-0",
      focusRing,
    )}
  ><span class="block px-3 py-2">{chrome.skipToContent}</span></a>
  <Nav
    copy={chrome.nav}
    brandCopy={chrome.brand}
    brandHomeHref={marketingHomeHref(locale)}
    {indexLinks}
    direction={chrome.direction}
  />
  <main id="main" tabindex="-1" class="flex flex-1 flex-col outline-none">{@render children()}</main>
  <MarketingFooter {locale} {chrome} year={data.year} />
  <MarketingTweaks {locale} triggerLabel={chrome.appearanceTrigger} />
</div>

<style>
  /* why: root +layout renders a sibling a[href="#main"] before [data-marketing-root], so hide it when this layout renders its localized skip link. */
  :global(a[href="#main"]:has(~ [data-marketing-root])) {
    display: none;
  }
</style>
