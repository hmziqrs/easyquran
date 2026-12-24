<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { page } from "$app/state";
  import { beforeNavigate, goto } from "$app/navigation";
  import { installReadTracker } from "#lib/analytics/read-tracker.js";
  import SaveToSheet from "#lib/components/bookmarks/SaveToSheet.svelte";
  import { AUDIO_ENABLED } from "#lib/audio/catalogue.js";
  import { browser, version } from "$app/env";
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

  let { children } = $props();
  let menuOpen = $state(false);
  // why: kit's default version name is the build time in ms, and the client gets it from the same HTML it hydrates.
  const footerYear = new Date(Number(version)).getUTCFullYear() || new Date().getUTCFullYear();
  const copy = getReaderUiCopy();
  setAppLocale(copy.locale);
  const SETTINGS_PATH = "/settings";
  const isNonReaderAppRoute = $derived(
    (page.route.id ?? "").endsWith("/settings") ||
      (page.route.id ?? "").endsWith("/downloads") ||
      (page.route.id ?? "").endsWith("/search") ||
      (page.route.id ?? "").endsWith("/bookmarks") ||
      (page.route.id ?? "").endsWith("/yours") ||
      (page.route.id ?? "").includes("/yours/cards/"),
  );

  const bareUrl = $derived(deLocalizeUrl(page.url.href));
  const barePathname = $derived(bareUrl.pathname.replace(/\/+$/, "") || "/");
  const canonicalReaderHref = $derived(
    `${barePathname}${bareUrl.search}${bareUrl.hash}` as QuranReaderHref,
  );
  function chromeLocaleHrefFor(locale: UiLocale, pathname: string): `/${string}` {
    if (pathname.startsWith("/yours/cards/")) {
      return locale === "en" ? "/surah" : "/ar/surah";
    }
    if (pathname === "/bookmarks" || pathname === "/yours") {
      return locale === "en" ? "/surah" : "/ar/surah";
    }
    if (pathname === "/search" || pathname === "/settings" || pathname === "/downloads") {
      return locale === "en" ? pathname : `/ar${pathname}`;
    }
    if (pathname.startsWith("/azkar")) {
      const bare = pathname.slice(1);
      return locale === "en" ? `/${bare}` : `/ar/${bare}`;
    }
    return readerHrefFor(locale, canonicalReaderHref);
  }
  const currentReaderHref = $derived(chromeLocaleHrefFor(copy.locale, barePathname));
  const footerLinks = $derived(
    footerLinksFor(copy.locale, copy.footerLinks, currentReaderHref, bookmarksPageHref()),
  );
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

  let readTracker: ReturnType<typeof installReadTracker> | null = null;
  beforeNavigate(({ willUnload }) => {
    if (!willUnload) readTracker?.beforeNavigate();
  });

  $effect(() => {
    if (isNonReaderAppRoute) return;
    const url = visibleUrl(page);
    const current = untrack(() => reader.mode);
    const param = parseModeParam(url);
    if (param && param !== current) reader.setMode(param);
    if (!modeParamMatches(url, current)) {
      goto(withModeParam(url, current), { state: page.state, shallow: true, replace: true }).catch(
        () => {},
      );
    }
  });

  $effect(() => {
    if (isNonReaderAppRoute) return;
    const url = visibleUrl(page);
    const parsed = parseMoreParam(url);
    if (parsed.length > 0) {
      const ids = untrack(() => stackedTranslations.ids);
      const known = knownMoreIds(parsed);
      if (known.length && !moreParamMatches(url, ids)) stackedTranslations.setIds(known);
    }
    const effective = untrack(() => stackedTranslations.ids);
    if (!moreParamMatches(url, effective)) {
      goto(withMoreParam(url, effective), { state: page.state, shallow: true, replace: true }).catch(
        () => {},
      );
    }
  });

  $effect(() => {
    quranWorker.setPreferredArabicSource(reader.arabicScript);
  });

  $effect(() => {
    const ids = stackedTranslations.activeIds;
    const lang = page.params.lang;
    const translator = page.params.translator;
    const routeTranslationId = lang && translator ? translationIdFromSegments(lang, translator) : null;
    const pinned = routeTranslationId ? [routeTranslationId, ...ids] : [...ids];
    void quranWorker.setPinnedTranslations(pinned).catch(() => {});
  });

  $effect(() => {
    let destroyed = false;
    let cleanup: (() => void) | undefined;

    void import("#lib/hotkeys.svelte.js").then(({ registerHotkey }) => {
      if (destroyed) return;
      const openSettingsHotkey = registerHotkey("Mod+,", (event) => {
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
    class="sr-only m-0 rounded-control border bg-background text-sm text-foreground focus-visible:not-sr-only focus-visible:absolute focus-visible:start-3 focus-visible:top-3 focus-visible:z-101"
  ><span class="block px-3 py-2">{copy.skipToContent}</span></a>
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
    class="flex-1 pb-32"
  >{@render children()}</main>
  <Footer
    year={footerYear}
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
  :global(a[href="#main"]:has(~ [data-reader-root])) {
    display: none;
  }
</style>
