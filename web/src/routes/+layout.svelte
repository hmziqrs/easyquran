<script lang="ts">
  import "./layout.css";
  import { onMount, untrack } from "svelte";
  import { afterNavigate, beforeNavigate } from "$app/navigation";
  import { version as buildVersion } from "$app/env";
  import { page, updated } from "$app/state";
  import { prefs } from "#lib/stores/prefs.svelte.js";
  import { consent } from "#lib/stores/consent.svelte.js";
  import { notifications } from "#lib/stores/notifications.svelte.js";
  import { update } from "#lib/offline/update.svelte.js";
  import { online } from "#lib/offline/online.svelte.js";
  import { offline } from "#lib/offline/offline-store.svelte.js";
  import { APP_READY } from "#lib/offline/messages.js";
  import { NotificationToast } from "#lib/components/notifications/index.js";
  import { GlobalSearch } from "#lib/components/search/index.js";
  import { AuthModalShell } from "#lib/components/auth/index.js";
  import { DownloadBar, UpdateToast } from "#lib/components/status/index.js";
  import { SITE } from "#lib/config/site.js";
  import { BRAND_SITE } from "#lib/config/brand-site.js";
  import { setBrandSite } from "@hmziqrs/brand-svelte/site";
  import { focusRing } from "@hmziqrs/brand-core/recipes";
  import { cn } from "#lib/utils.js";
  import { siteJsonLdGraph } from "#lib/seo/site-schema.js";
  import { startAnalytics } from "#lib/boot/analytics.js";
  import ConsentBanner from "@hmziqrs/brand-svelte/components/consent-banner.svelte";
  import { writeConsent } from "@hmziqrs/brand-core/consent";
  import { DEFAULT_UI_LOCALE, isUiLocale } from "#lib/i18n/locales.js";
  import { marketingHref } from "#lib/i18n/marketing.js";
  import {
    analytics_notice_body,
    analytics_notice_ok,
    analytics_notice_policy,
    analytics_notice_title,
  } from "#lib/i18n/m/analytics-notice.js";
  import { skip_to_content } from "#lib/i18n/m/chrome.js";
  import { startMinorGate } from "#lib/boot/minor-gate.svelte.js";
  import { startNotesOwnerSync } from "#lib/boot/notes-owner.svelte.js";
  import { startPreferenceSync } from "#lib/preferences/sources.svelte.js";
  import { isAppealPath } from "#lib/appeal/route.js";
  import { startCrashReporting } from "#lib/boot/crash-reporting.js";
  import { deLocalizeUrl, getLocale } from "#lib/paraglide/runtime.js";
  import { copyIndopakSelection } from "#lib/quran/view/indopak-copy.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { installPurgeHook } from "#lib/auth/purge-hook.js";
  import { bookmarks } from "#lib/bookmarks/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { sessions } from "#lib/sessions/store.svelte.js";
  import { installEntryTagging, isReaderRouteId, noteLeaving } from "#lib/sessions/entry.js";
  import { localeSuggest } from "#lib/i18n/locale-suggest.svelte.js";
  import LocaleSuggest from "#lib/components/i18n/LocaleSuggest.svelte";
  import { Toaster } from "@hmziqrs/brand-svelte/ui/sonner";
  import { toast } from "svelte-sonner";
  import { getBookmarksCopy } from "#lib/i18n/bookmarks-copy.js";
  import { reader_notes_save_failed } from "#lib/i18n/m/reader.js";
  import { onNoteWriteFailed } from "#lib/stores/reader-persistence.svelte.js";

  let { children } = $props();

  setBrandSite(BRAND_SITE);

  let offlineTeardown: (() => void) | null = null;
  const NON_READER_FIRST_SEGMENTS = new Set([
    "about",
    "faq",
    "contact",
    "changelog",
    "privacy",
    "terms",
    "dmca",
    "login",
    "register",
    "forgot-password",
    "verify-email",
    "account",
    "auth",
    "health",
    "_quran",
    "offline",
    "sitemap.xml",
    "sitemap-index.xml",
    "sitemap-0.xml",
    "llms.txt",
    "llms-full.txt",
    "firebase-config.js",
  ]);

  function isReaderSurfacePath(pathname: string): boolean {
    const first = pathname.split("/")[1] ?? "";
    return first !== "" && !NON_READER_FIRST_SEGMENTS.has(first);
  }
  let firstPaintComplete = false;
  let paintFrame = 0;
  let postPaintFrame = 0;
  let offlineBootGeneration = 0;
  let offlineBootPending = false;
  const ensureOfflineEngine = (pathname: string): void => {
    const canonicalPath = deLocalizeUrl(new URL(pathname, location.origin)).pathname;
    if (!isReaderSurfacePath(canonicalPath)) return;
    if (offlineTeardown || offlineBootPending) return;
    const generation = offlineBootGeneration;
    offlineBootPending = true;
    void import("#lib/boot/offline-engine.js")
      .then(({ startOfflineEngine }) => {
        if (generation !== offlineBootGeneration) return;
        offlineTeardown = startOfflineEngine();
      })
      .catch(() => {})
      .finally(() => {
        if (generation === offlineBootGeneration) offlineBootPending = false;
      });
  };

  const ANALYTICS_NOTICE_KEY = "easyquran.analyticsNotice.v1";
  const noticeLocale = $derived.by(() => {
    const current = getLocale();
    return isUiLocale(current) ? current : DEFAULT_UI_LOCALE;
  });
  const noticeOptions = $derived({ locale: noticeLocale } as const);
  const noticePolicyHref = $derived(marketingHref("privacy", noticeLocale) ?? "/privacy");
  const showConsentBanner = $derived(!isAppealPath(page.url.pathname));

  onMount(() => {
    try {
      if (localStorage.getItem(ANALYTICS_NOTICE_KEY) === "true") {
        writeConsent({ analytics: true }, ANALYTICS_NOTICE_KEY);
      }
    } catch {}
    installPurgeHook(authState);
    authState.hydrate();
    bookmarks.hydrate();
    consent.hydrate();
    prefs.hydrate();
    prefs.apply();
    notifications.hydrate();
    update.hydrate();
    online.hydrate();
    offline.hydrate();

    const thirdParty = isAppealPath(location.pathname)
      ? []
      : [startMinorGate(), startAnalytics(), startCrashReporting()];
    const cleanups = [
      ...thirdParty,
      startPreferenceSync(),
      startNotesOwnerSync(),
      installEntryTagging(),
      bookmarks.onMerged((count) => toast(getBookmarksCopy().merged(count))),
      onNoteWriteFailed(() => toast.error(reader_notes_save_failed(undefined, noticeOptions), { id: "notes-save-failed" })),
    ];

    const postAppReady = (): void => {
      const ctrl = navigator.serviceWorker?.controller;
      if (ctrl) ctrl.postMessage({ type: APP_READY, version: buildVersion });
    };
    postAppReady();
    let controlled = Boolean(navigator.serviceWorker?.controller);
    const onControllerChange = (): void => {
      if (!controlled) postAppReady();
      controlled = true;
    };
    navigator.serviceWorker?.addEventListener("controllerchange", onControllerChange);
    cleanups.push(() => navigator.serviceWorker?.removeEventListener("controllerchange", onControllerChange));

    paintFrame = requestAnimationFrame(() => {
      postPaintFrame = requestAnimationFrame(() => {
        firstPaintComplete = true;
        ensureOfflineEngine(location.pathname);
      });
    });

    return () => {
      cancelAnimationFrame(paintFrame);
      cancelAnimationFrame(postPaintFrame);
      for (const teardown of cleanups) teardown();
      offlineBootGeneration += 1;
      offlineBootPending = false;
      notifications.dispose();
      update.dispose();
      online.dispose();
      offlineTeardown?.();
      offlineTeardown = null;
    };
  });

  $effect(() => {
    const status = authState.status;
    const user = authState.user;
    untrack(() => bookmarks.onAuthChanged());
    untrack(() => sessions.onAuthTransition());
    untrack(() => preferences.onAuthTransition());
    untrack(() => { void notifications.onAuthChanged(status, user?.id ?? null); });
  });

  beforeNavigate(({ willUnload, to, from }) => {
    noteLeaving(isReaderRouteId(from?.route.id));
    if (
      !("serviceWorker" in navigator) &&
      updated.current &&
      !willUnload &&
      to?.url
    ) {
      location.href = to.url.href;
    }
  });

  afterNavigate((navigation) => {
    // why: SvelteKit 3 shallow replace-gotos fire navigation hooks without moving the page.
    if (navigation.shallow) return;
    if (navigation.type !== "enter") {
      // why: the analytics SDK's collection flag is unset on enter, so an earlier event would use default consent.
      if (!isAppealPath(location.pathname) && consent.analyticsAllowed) {
        void import("#lib/firebase/analytics.js")
          .then(({ pageView }) => pageView(location.pathname))
          .catch(() => {});
      }
      localeSuggest.evaluate(location.pathname);
    }
    if (firstPaintComplete) ensureOfflineEngine(location.pathname);
  });

  const jsonLdText = JSON.stringify(siteJsonLdGraph());
</script>

<svelte:document oncopy={copyIndopakSelection} />

<svelte:head>
  <link rel="icon" type="image/x-icon" sizes="16x16 32x32 48x48" href="/favicon.ico" />
  <link rel="icon" type="image/png" sizes="32x32" href="/icons/icon-32.png" />
  <link rel="icon" type="image/png" sizes="16x16" href="/icons/icon-16.png" />
  <link rel="icon" type="image/svg+xml" sizes="any" href="/favicon.svg" />
  <link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png" />
  <link rel="manifest" href="/manifest.webmanifest" />
  <meta name="application-name" content={SITE.name} />
  <svelte:element this={"script"} type="application/ld+json">{jsonLdText}</svelte:element>
</svelte:head>

<a
  href="#main"
  data-slot="skip-link"
  class={cn(
    "sr-only rounded-control border bg-background text-sm text-foreground focus-visible:not-sr-only focus-visible:absolute focus-visible:start-2 focus-visible:top-2 focus-visible:z-[100] focus-visible:m-0",
    focusRing,
  )}><span class="block px-3 py-2">{skip_to_content(undefined, noticeOptions)}</span></a
>
<NotificationToast />
<UpdateToast />
<Toaster
  position="bottom-center"
  offset={{ bottom: "calc(24px + var(--eq-dock-h, 0px) + var(--eq-status-h, 0px))" }}
  mobileOffset={{ bottom: "calc(16px + var(--eq-dock-h, 0px) + var(--eq-status-h, 0px))" }}
/>
<DownloadBar />
<GlobalSearch />
<AuthModalShell />
{#if showConsentBanner}
  <ConsentBanner
    mode="notice"
    storageKey={ANALYTICS_NOTICE_KEY}
    policy={noticePolicyHref}
    title={analytics_notice_title(undefined, noticeOptions)}
    lede={analytics_notice_body(undefined, noticeOptions)}
    labels={{
      acknowledge: analytics_notice_ok(undefined, noticeOptions),
      policy: analytics_notice_policy(undefined, noticeOptions),
    }}
  />
{/if}
<LocaleSuggest />
{@render children()}
