<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { page } from "$app/state";
  import { beforeNavigate, goto } from "$app/navigation";
  import { installReadTracker } from "#lib/analytics/read-tracker.js";
  import SaveToSheet from "#lib/components/bookmarks/SaveToSheet.svelte";
  import { AUDIO_ENABLED } from "#lib/audio/catalogue.js";
  import { browser } from "$app/env";
  import amiriArabic from "@fontsource/amiri/files/amiri-arabic-400-normal.woff2?url";
  import { Nav } from "#lib/components/nav/index.js";
  import { Footer } from "#lib/components/footer/index.js";
  import { Tweaks } from "#lib/components/tweaks/index.js";
  import { SITE } from "#lib/config/site.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import { footerLinksFor } from "#lib/i18n/footer-links.js";
  import { setAppLocale } from "#lib/i18n/app-locale.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { bookmarksPageHref, readerHrefFor, yoursPageHref, type QuranReaderHref } from "#lib/i18n/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { marketingHomeHref } from "#lib/i18n/marketing-copy.js";
  import { deLocalizeUrl } from "#lib/paraglide/runtime.js";
  import { prefs } from "#lib/stores/prefs.svelte.js";
  import { isReaderRouteId } from "#lib/sessions/entry.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import { modeParamMatches, parseModeParam, withModeParam } from "#lib/reader/mode-param.js";
  import { moreParamMatches, parseMoreParam, withMoreParam } from "#lib/reader/more-param.js";
  import { visibleUrl } from "#lib/reader/visible-url.js";
  import { quranWorker } from "#lib/quran/worker-client.js";
  import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
  import { translationIdFromSegments } from "#lib/data/quran.js";
  import { removeJSON } from "#lib/storage/index.js";

  let { data, children } = $props();
  let menuOpen = $state(false);
  const copy = getReaderUiCopy();
  // De-localized app pages (/app/bookmarks, ...) cannot recover this locale from their own URL;
  // publish it so their copy follows the same locale the nav/footer render.
  setAppLocale(copy.locale);
  const SETTINGS_PATH = "/settings";
  const isNonReaderAppRoute = $derived(
    (page.route.id ?? "").endsWith("/settings") ||
      (page.route.id ?? "").endsWith("/downloads") ||
      (page.route.id ?? "").endsWith("/search") ||
      (page.route.id ?? "").endsWith("/bookmarks") ||
      (page.route.id ?? "").endsWith("/yours") ||
      // Nested personal detail: skips the ?mode/?more URL-sync exactly like its
      // /yours parent (additive — the endsWith pins above stay intact).
      (page.route.id ?? "").includes("/yours/cards/"),
  );

  const bareUrl = $derived(deLocalizeUrl(page.url.href));
  const barePathname = $derived(bareUrl.pathname.replace(/\/+$/, "") || "/");
  const canonicalReaderHref = $derived(
    // SAFETY: this layout only mounts on (application) routes and deLocalizeUrl
    // strips the /ar prefix, so the rebuilt path is always a reader route or a
    // bounded app page.
    `${barePathname}${bareUrl.search}${bareUrl.hash}` as QuranReaderHref,
  );
  /**
   * Footer reader target, resolved per locale. Reader routes
   * resolve in place through readerHrefFor. /search and /settings have real /ar
   * twins (Q1): the footer links the sibling product URL directly —
   * deliberately NOT through readerHrefFor, whose validator rejects product
   * paths (that throw is what 500'd the first preview cut). /bookmarks and
   * /yours stay personal en-only routes: every chrome link falls back to the
   * /surah index.
   */
  function chromeLocaleHrefFor(locale: UiLocale, pathname: string): `/${string}` {
    if (pathname.startsWith("/yours/cards/")) {
      // Per-card detail: a 3-segment personal path isReaderPathname rejects, so
      // it must resolve before the readerHrefFor fallthrough (that validator
      // throws on product paths). Falls back to the /surah index like /yours.
      return locale === "en" ? "/surah" : "/ar/surah";
    }
    if (pathname === "/bookmarks" || pathname === "/yours") {
      return locale === "en" ? "/surah" : "/ar/surah";
    }
    if (pathname === "/search" || pathname === "/settings" || pathname === "/downloads") {
      return locale === "en" ? pathname : `/ar${pathname}`;
    }
    if (pathname.startsWith("/azkar")) {
      // Curated snippet pages (Feature 7.2): localized editorial twins, never
      // routed through readerHrefFor.
      const bare = pathname.slice(1);
      return locale === "en" ? `/${bare}` : `/ar${bare}`;
    }
    return readerHrefFor(locale, canonicalReaderHref);
  }
  const currentReaderHref = $derived(chromeLocaleHrefFor(copy.locale, barePathname));
  const footerLinks = $derived(
    footerLinksFor(copy.locale, copy.footerLinks, currentReaderHref, bookmarksPageHref()),
  );
  // Inline desktop nav links — the same reader indexes the marketing header links.
  const indexLinks = $derived([
    { label: copy.index.surahsTitle, href: publicHref(readerHrefFor(copy.locale, "/surah")) },
    { label: copy.index.juzTitle, href: publicHref(readerHrefFor(copy.locale, "/juz")) },
    { label: copy.index.pagesTitle, href: publicHref(readerHrefFor(copy.locale, "/pages")) },
    { label: copy.index.yoursTitle, href: publicHref(yoursPageHref()) },
  ]);
  const knownMoreIds = (ids: readonly string[]): string[] =>
    ids.filter((id) => TRANSLATION_CATALOGUE_BY_ID.has(id));

  function openSettings(): void {
    void goto(publicHref(SETTINGS_PATH));
  }

  onMount(() => {
    // One-shot cleanup of the retired primary-translation store's key; the
    // no-op read keeps users' localStorage free of the dead blob.
    removeJSON("easyquran.reader.source");
    reader.hydrate(parseModeParam(visibleUrl(page)) ?? undefined);
    const moreIds = knownMoreIds(parseMoreParam(visibleUrl(page)));
    if (moreIds.length) stackedTranslations.setIds(moreIds);
    document.documentElement.dataset.readerHydrated = "true";

    const syncMenu = (): void => {
      menuOpen = document.getElementById("site-panel") !== null;
    };
    syncMenu();
    const observer = new MutationObserver(syncMenu);
    observer.observe(document.body, { childList: true, subtree: true });
    readTracker = installReadTracker();

    return () => {
      observer.disconnect();
      readTracker?.dispose();
      readTracker = null;
    };
  });

  // Reading insights: verses still on screen get counted before the page goes.
  let readTracker: ReturnType<typeof installReadTracker> | null = null;
  beforeNavigate(({ willUnload }) => {
    if (!willUnload) readTracker?.beforeNavigate();
  });

  $effect(() => {
    if (isNonReaderAppRoute) return;
    // kit 3: shallow writes land in page.shallow.url, never page.url — read the
    // visible URL or this effect loops re-issuing its own write forever.
    const url = visibleUrl(page);
    const current = untrack(() => reader.mode);
    const param = parseModeParam(url);
    if (param && param !== current) reader.setMode(param);
    if (!modeParamMatches(url, current)) {
      // Kit 3 deprecated replaceState(); a shallow replace-goto is the same
      // update_state({ replace: true }) write. The catch swallows the dev-only
      // race where navigation disposes this reader layout before the router
      // finishes initializing; the next navigation restores the mode parameter.
      goto(withModeParam(url, current), { state: page.state, shallow: true, replace: true }).catch(
        () => {},
      );
    }
  });

  $effect(() => {
    if (isNonReaderAppRoute) return;
    // Same kit 3 shallow-routing rule as the mode effect above.
    const url = visibleUrl(page);
    const parsed = parseMoreParam(url);
    if (parsed.length > 0) {
      const ids = untrack(() => stackedTranslations.ids);
      const known = knownMoreIds(parsed);
      if (known.length && !moreParamMatches(url, ids)) stackedTranslations.setIds(known);
    }
    const effective = untrack(() => stackedTranslations.ids);
    if (!moreParamMatches(url, effective)) {
      // Same shallow replace-goto as the mode effect above; the catch covers
      // the dev-only cold-load race where the router is not initialized yet —
      // the next navigation re-runs this effect and syncs the URL.
      goto(withMoreParam(url, effective), { state: page.state, shallow: true, replace: true }).catch(
        () => {},
      );
    }
  });

  // Reader script preference → worker default for Arabic reads without a pinned
  // source. Arabic routes stay canonical/SSG (uthmani first paint); the variant
  // corpus is served by the worker/API upgrade after hydration.
  $effect(() => {
    quranWorker.setPreferredArabicSource(reader.arabicScript);
  });

  $effect(() => {
    // activeIds (not ids): a paused stack keeps its selections but pins nothing.
    const ids = stackedTranslations.activeIds;
    const lang = page.params.lang;
    const translator = page.params.translator;
    const routeTranslationId = lang && translator ? translationIdFromSegments(lang, translator) : null;
    const pinned = routeTranslationId ? [routeTranslationId, ...ids] : [...ids];
    void quranWorker.setPinnedTranslations(pinned).catch(() => {});
  });

  // Registered asynchronously so `@tanstack/hotkeys` stays out of the initial bundle — same
  // shape as GlobalSearch.svelte. Mod+, opens the settings page from any reader surface.
  $effect(() => {
    let destroyed = false;
    let cleanup: (() => void) | undefined;

    void import("#lib/hotkeys.svelte.js").then(({ registerHotkey }) => {
      if (destroyed) return;
      const openSettingsHotkey = registerHotkey("Mod+,", (event) => {
        // IME: don't let a composition session's chord hijack the page.
        if (event.isComposing) return;
        openSettings();
      }, { meta: { name: "Open settings" } });
      cleanup = () => {
        openSettingsHotkey.unregister();
      };
    });

    return () => {
      destroyed = true;
      cleanup?.();
    };
  });

  // Dynamic import on purpose: the reader appearance panel's copy spans several message
  // namespaces (reader-settings, controls, settings, reader) and nothing renders until the user
  // opens the panel. See documentation/quran-system.md (Part 2, Message chunking).
  const loadReaderSettingsCopy = async () => {
    const { getReaderSettingsCopy } = await import("#lib/i18n/reader-settings-copy.js");
    return getReaderSettingsCopy(copy.locale);
  };
  const showAudioDock = $derived(
    prefs.audioPlayer === "everywhere" || isReaderRouteId(page.route.id),
  );
</script>

<svelte:head>
  <link rel="preload" href={amiriArabic} as="font" type="font/woff2" crossorigin="anonymous" />
</svelte:head>

<div lang={copy.locale} dir={copy.direction} data-reader-root class="flex min-h-screen flex-col">
  <a
    href="#main"
    class="sr-only m-0 focus:not-sr-only focus:absolute focus:start-3 focus:top-3 focus:z-[101] focus:rounded-control focus:bg-surface focus:px-3 focus:py-2 focus:text-sm focus:text-foreground"
  >{copy.skipToContent}</a>
  <Nav
    collapsible
    copy={copy.nav}
    brandCopy={{ homeLabel: copy.nav.homeLabel(SITE.name) }}
    brandHomeHref={marketingHomeHref(copy.locale)}
    {indexLinks}
    direction={copy.direction}
  />
  <main
    id="main"
    tabindex="-1"
    inert={menuOpen || undefined}
    aria-hidden={menuOpen || undefined}
    class="flex-1 pb-28"
  >{@render children()}</main>
  <Footer
    year={data.year}
    copy={copy.footer}
    links={footerLinks}
    homeHref={marketingHomeHref(copy.locale)}
  />
</div>
<SaveToSheet />
{#if AUDIO_ENABLED && browser && showAudioDock}
  {#await import("#lib/components/audio/AudioDock.svelte") then dock}
    <dock.default />
  {/await}
{/if}
<Tweaks
  locale={copy.locale}
  triggerLabel={copy.appearanceTrigger}
  loadCopy={loadReaderSettingsCopy}
/>

<style>
  /* Hide the root layout's skip link when this layout provides its own (both
       target #main, so two rendered on focus). The old body > a selector never
       matched — SvelteKit wraps body content in a single div — so both links
       showed. The root link is a SIBLING of [data-reader-root] (the root
       layout renders it ahead of the children render), while this layout's
       own link lives inside the div and never matches. */
  :global(a[href="#main"]:has(~ [data-reader-root])) {
    display: none;
  }
</style>
