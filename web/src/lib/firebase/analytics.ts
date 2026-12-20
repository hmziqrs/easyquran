import { browser } from "$app/env";
import type { Analytics, ConsentSettings, AnalyticsCallOptions } from "firebase/analytics";

import { isReaderSurfacePath } from "#lib/i18n/reader.js";

import { isConfigured, initApp } from "./index";

type AnalyticsParams = Record<string, string | number | boolean | null | undefined>;

let analytics: Analytics | null = null;
let initPromise: Promise<Analytics | null> | null = null;

export function initAnalytics(): Promise<Analytics | null> {
  if (!browser || !isConfigured) return Promise.resolve(null);
  initPromise ??= (async () => {
    try {
      const core = await initApp();
      if (!core) return null;
      const { isSupported, getAnalytics } = await import("firebase/analytics");
      if (!(await isSupported())) return null;
      analytics = getAnalytics(core);
    } catch {
      return analytics;
    }
    return analytics;
  })();
  return initPromise;
}

async function ready(): Promise<Analytics | null> {
  if (!analytics) await initAnalytics();
  return analytics;
}

async function withAnalytics(fn: (a: Analytics, mod: typeof import("firebase/analytics")) => void): Promise<void> {
  const a = await ready();
  if (!a) return;
  try {
    const mod = await import("firebase/analytics");
    fn(a, mod);
  } catch {
    void 0;
  }
}

export function track(name: string, params?: AnalyticsParams, options?: AnalyticsCallOptions): Promise<void> {
  return withAnalytics((a, m) => {
    m.logEvent(a, name, params, options);
  });
}

export function scrubReaderPath(path: string): string {
  const sansLocale = path === "/ar" || path.startsWith("/ar/") ? path.slice(3) || "/" : path;
  if (isReaderSurfacePath(sansLocale)) return "/reader";
  if (/^\/yours\/cards\/[^/]+$/u.test(sansLocale)) return "/yours/cards";
  return path;
}

export function pageView(path: string, title?: string): Promise<void> {
  const reported = scrubReaderPath(path);
  const screen = reported === "/" ? "home" : reported.replace(/^\//, "").replace(/\/$/, "") || "home";
  return track("screen_view", {
    firebase_screen: screen,
    firebase_screen_class: screen,
    page_title: title ?? screen,
    page_location: `${location.origin}${reported}`,
  });
}

export function setCurrentScreen(name: string): Promise<void> {
  return withAnalytics((a, m) => m.setCurrentScreen(a, name));
}

export function setUserProperties(properties: AnalyticsParams, options?: AnalyticsCallOptions): Promise<void> {
  return withAnalytics((a, m) => m.setUserProperties(a, properties, options));
}

export async function setConsentState(settings: ConsentSettings): Promise<void> {
  if (!browser || !isConfigured) return;
  try {
    const { setConsent } = await import("firebase/analytics");
    setConsent(settings);
  } catch {
    void 0;
  }
}

export function setAnalyticsCollectionEnabled(enabled: boolean): Promise<void> {
  return withAnalytics((a, m) => m.setAnalyticsCollectionEnabled(a, enabled));
}

export async function logException(description: string, fatal = false): Promise<void> {
  await track("exception", { description, fatal });
}
