<script lang="ts">
  import { focusRing } from "@hmziqrs/brand-core/recipes";
  import { page } from "$app/state";
  import { Nav } from "#lib/components/nav/index.js";
  import { Footer } from "#lib/components/footer/index.js";
  import { marketingFooterLinks, resolveChromeCopy } from "#lib/i18n/chrome-copy.js";
  import { marketingHomeHref, marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { readerHrefFor, yoursPageHref } from "#lib/i18n/reader.js";
  import { cn } from "#lib/utils.js";
  import { Tweaks } from "#lib/components/tweaks/index.js";

  let { data, children } = $props();

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const overHero = $derived(page.route.id === "/(marketing)");
  const chrome = $derived(resolveChromeCopy(locale));
  const indexLinks = $derived([
    { label: chrome.index.surahs, href: publicHref(readerHrefFor(locale, "/surah")) },
    { label: chrome.index.juz, href: publicHref(readerHrefFor(locale, "/juz")) },
    { label: chrome.index.pages, href: publicHref(readerHrefFor(locale, "/pages")) },
    { label: chrome.index.yours, href: publicHref(yoursPageHref()) },
  ]);
  const footerLinks = $derived(marketingFooterLinks(locale));
  const loadAppearanceCopy = async () => {
    const { resolveAppearanceCopy } = await import("#lib/i18n/appearance-copy.js");
    return resolveAppearanceCopy(locale);
  };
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
    {overHero}
  />
  <main
    id="main"
    tabindex="-1"
    class={cn("flex flex-1 flex-col outline-none", !overHero && "pt-(--nav-h)")}
  >{@render children()}</main>
  <Footer year={data.year} copy={chrome.footer} links={footerLinks} homeHref={marketingHomeHref(locale)} />
  <Tweaks {locale} triggerLabel={chrome.appearanceTrigger} loadCopy={loadAppearanceCopy} showReaderTools={false} />
</div>

<style>
  /* why: root +layout renders a sibling a[href="#main"] before [data-marketing-root], so hide it when this layout renders its localized skip link. */
  :global(a[href="#main"]:has(~ [data-marketing-root])) {
    display: none;
  }
</style>
