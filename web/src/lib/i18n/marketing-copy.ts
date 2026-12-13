import type { NotificationsCopy } from "#lib/components/notifications/notifications-copy.js";
import type { OfflinePackCopy } from "#lib/components/status/offline-pack-copy.js";
import type { AccentId, SurfaceId, ThemeMode } from "#lib/config/site.js";
import { SUPPORTED_UI_LOCALES, UI_LOCALES, uiDirection, type UiLocale } from "#lib/i18n/locales.js";
import { marketingHref } from "#lib/i18n/marketing.js";
import { readerHrefFor } from "#lib/i18n/reader.js";

export const MARKETING_LOCALES = SUPPORTED_UI_LOCALES;
export type MarketingLocale = UiLocale;
export type MarketingDirection = "ltr" | "rtl";

export interface LocaleLink {
  locale: MarketingLocale;
  direction: MarketingDirection;
  label: string;
  href: `/${string}`;
  current: boolean;
}

export interface BrandResolvedCopy {
  homeLabel: string;
}

export interface NavResolvedCopy {
  primaryLabel: string;
  offlineLabel: string;
  offlineTitle: string;
  offlineDetail: string;
  searchQuran: string;
  searchPage: string;
  account: string;
  signIn: string;
  settings: string;
  bookmarks: string;
  openPanel: string;
  closePanel: string;
  sitePanel: string;
  appearance: string;
  toggleTheme: string;
  theme: string;
  themeNames: Record<ThemeMode, string>;
}

export interface FooterResolvedCopy {
  blurb: string;
  socialX: string;
  productHeading: string;
  productLabel: string;
  companyHeading: string;
  companyLabel: string;
  legalHeading: string;
  legalLabel: string;
  builtBy: string;
  projectBy: string;
}

export interface FooterLink {
  id: string;
  href: `/${string}`;
  label: string;
}

export interface MarketingFooterLinks {
  product: FooterLink[];
  company: FooterLink[];
  legal: FooterLink[];
}

export interface SurfaceResolvedCopy {
  label: string;
  note: string;
}

export interface TweaksResolvedCopy {
  settings: string;
  theme: string;
  closePanel: string;
  mode: string;
  surface: string;
  accent: string;
  customColours: string;
  clear: string;
  offlinePack?: OfflinePackCopy;
  notifications?: NotificationsCopy;
  seedNames: Record<"bg" | "accent" | "pop", string>;
  colourLabel: string;
  accentOptionLabel: (name: string) => string;
  colourInputLabel: (name: string) => string;
  preset: string;
  resetToPresetLabel: (name: string) => string;
  toggleStatusLabel: (name: string, status: string) => string;
  derivedColours: string;
  copied: string;
  copyCss: string;
  reset: string;
  on: string;
  off: string;
  themeNames: Record<ThemeMode, string>;
  surfaces: Record<SurfaceId, SurfaceResolvedCopy>;
  accents: Record<AccentId, string>;
}

export type LandingHue = 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8;

export interface LandingResolvedCopy {
  heroTitleFull: string;
  bismillah: string;
  bismillahMeaning: string;
  iqra: string;
  iqraMeaning: string;
  searchLabel: string;
  searchPlaceholder: string;
  oftenOpened: string;
  indexLabel: string;
  indexSurahs: string;
  indexJuz: string;
  indexPages: string;
  indexYours: string;
  cardSurahsDesc: string;
  cardJuzDesc: string;
  cardPagesDesc: string;
  cardAzkarTitle: string;
  cardAzkarDesc: string;
  cardBookmarksTitle: string;
  cardBookmarksDesc: string;
  cardYoursDesc: string;
  ayahCount: (count: number) => string;
}

export interface MarketingSeoCopy {
  title: string;
  description: string;
  imageAlt: string;
}

export interface MarketingResolvedCopy {
  locale: MarketingLocale;
  direction: MarketingDirection;
  skipToContent: string;
  brand: BrandResolvedCopy;
  nav: NavResolvedCopy;
  footer: FooterResolvedCopy;
  tweaks: TweaksResolvedCopy;
  landing: LandingResolvedCopy;
  seo: MarketingSeoCopy;
}

export function marketingLocaleFromPath(pathname: string): MarketingLocale {
  return pathname === "/ar" || pathname.startsWith("/ar/") ? "ar" : "en";
}

export function marketingDirection(locale: MarketingLocale): MarketingDirection {
  return uiDirection(locale);
}

export function marketingHomeHref(locale: MarketingLocale): "/" | "/ar/" {
  const href = marketingHref("home", locale);
  if (href === null) {
    throw new Error(`marketingHomeHref: "home" is not published for locale "${locale}"`);
  }
  // SAFETY: "home" is published for exactly en+ar and MARKETING_PATHS.home is "/", so the checked localizeHref output is "/" for en or "/ar/" for ar — no other value can pass the null check above.
  return href as "/" | "/ar/";
}

export function marketingReaderHomeHref(locale: MarketingLocale): "/surah" | "/ar/surah" {
  // SAFETY: readerHrefFor validates "/surah" (a bounded reader index) and
  // returns exactly the unprefixed path for en and "/ar" + path for ar.
  return readerHrefFor(locale, "/surah") as "/surah" | "/ar/surah";
}

export function marketingLocaleLinks(current: MarketingLocale): LocaleLink[] {
  return MARKETING_LOCALES.map((locale) => ({
    locale,
    direction: UI_LOCALES[locale].direction,
    label: UI_LOCALES[locale].endonym,
    href: marketingHomeHref(locale),
    current: locale === current,
  }));
}
