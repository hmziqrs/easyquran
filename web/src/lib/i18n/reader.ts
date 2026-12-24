import { assertUiLocale, type UiLocale } from "#lib/i18n/locales.js";
import { localizeHref } from "#lib/paraglide/runtime.js";

export type QuranReaderHref = `/${string}`;
export type LocalizedReaderHref<Locale extends UiLocale = UiLocale> = Locale extends "ar"
  ? `/ar${string}`
  : QuranReaderHref;

const SURAH_SEGMENT = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const CONTENT_LANGUAGE_SEGMENT = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const TRANSLATOR_SEGMENT = /^[a-z0-9]+(?:[._-][a-z0-9]+)*$/;
const POSITIVE_INTEGER_SEGMENT = /^[1-9]\d*$/;
const RANGE_SEGMENT_KINDS = new Set(["page", "juz", "hizb"]);
const RESERVED_SURAH_SEGMENTS = new Set([
  "juz",
  "page",
  "hizb",
  "rub",
  "t",
  "surah",
  "pages",
  "yours",
  "azkar",
  "search",
  "settings",
  "downloads",
  "bookmarks",
  "about",
  "faq",
  "contact",
  "changelog",
  "privacy",
  "terms",
  "login",
  "register",
  "forgot-password",
  "verify-email",
  "account",
  "auth",
  "health",
  "design",
]);
const READER_INDEX_SEGMENTS = new Set(["juz", "surah", "pages", "azkar"]);

function hasUnsafeUrlCharacter(value: string): boolean {
  for (const character of value) {
    const codePoint = character.codePointAt(0);
    if (codePoint === undefined || codePoint <= 0x20 || codePoint === 0x7f || character === "\\") {
      return true;
    }
  }
  return false;
}

function hasValidPercentEncoding(value: string): boolean {
  for (let index = value.indexOf("%"); index >= 0; index = value.indexOf("%", index + 1)) {
    if (!/^[0-9a-f]{2}$/i.test(value.slice(index + 1, index + 3))) return false;
  }
  return true;
}

function hasEncodedControlCharacter(value: string): boolean {
  for (let index = value.indexOf("%"); index >= 0; index = value.indexOf("%", index + 3)) {
    const byte = Number.parseInt(value.slice(index + 1, index + 3), 16);
    if (byte <= 0x1f || byte === 0x7f) return true;
  }
  return false;
}

function earliestIndex(a: number, b: number): number {
  if (a < 0) return b;
  if (b < 0) return a;
  return Math.min(a, b);
}

function splitHref(value: string) {
  const queryIndex = value.indexOf("?");
  const fragmentIndex = value.indexOf("#");
  const suffixIndex = earliestIndex(queryIndex, fragmentIndex);

  if (suffixIndex < 0) return { pathname: value, suffix: "" };
  return { pathname: value.slice(0, suffixIndex), suffix: value.slice(suffixIndex) };
}

function hasEmptyQueryOrFragment(value: string): boolean {
  const { suffix } = splitHref(value);
  if (suffix === "") return false;
  if (suffix === "?" || suffix === "#" || suffix === "?#") return true;

  if (suffix.startsWith("?")) {
    const fragmentIndex = suffix.indexOf("#");
    if (fragmentIndex === 1) return true;
    if (fragmentIndex >= 0 && fragmentIndex === suffix.length - 1) return true;
  }
  return false;
}

function isSurahSegment(value: string): boolean {
  return SURAH_SEGMENT.test(value) && !RESERVED_SURAH_SEGMENTS.has(value);
}

function isContentLanguageSegment(value: string): boolean {
  return CONTENT_LANGUAGE_SEGMENT.test(value);
}

function isTranslatorSegment(value: string): boolean {
  return TRANSLATOR_SEGMENT.test(value);
}

function isPositiveIntegerSegment(value: string): boolean {
  return POSITIVE_INTEGER_SEGMENT.test(value);
}

function isRangeSegmentKind(value: string): boolean {
  return RANGE_SEGMENT_KINDS.has(value);
}

export function isReaderSurfacePath(pathname: string): boolean {
  return isReaderPathname(pathname);
}

function isReaderRangePath(segments: readonly string[]): boolean {
  const [first, second] = segments;
  if (first === undefined || second === undefined) return false;
  return (
    (isRangeSegmentKind(first) && isPositiveIntegerSegment(second)) || (first === "azkar" && isSurahSegment(second))
  );
}

function isTranslatedSurahPath(segments: readonly string[]): boolean {
  const [surah, marker, lang, translator] = segments;
  if (surah === undefined || marker !== "t" || lang === undefined || translator === undefined) {
    return false;
  }
  return isSurahSegment(surah) && isContentLanguageSegment(lang) && isTranslatorSegment(translator);
}

function isTranslatedRangePath(segments: readonly string[]): boolean {
  const [marker, lang, translator, kind, last] = segments;
  if (marker !== "t" || lang === undefined || translator === undefined || kind === undefined || last === undefined) {
    return false;
  }
  if (!isContentLanguageSegment(lang) || !isTranslatorSegment(translator)) return false;
  if (kind === "azkar") return isSurahSegment(last);
  return isRangeSegmentKind(kind) && isPositiveIntegerSegment(last);
}

function isReaderPathname(pathname: string): boolean {
  if (!pathname.startsWith("/") || pathname === "/") return false;

  const segments = pathname.slice(1).split("/");
  if (segments.some((segment) => segment === "")) return false;

  switch (segments.length) {
    case 1: {
      const only = segments[0];
      return only !== undefined && (READER_INDEX_SEGMENTS.has(only) || isSurahSegment(only));
    }
    case 2:
      return isReaderRangePath(segments);
    case 4:
      return isTranslatedSurahPath(segments);
    case 5:
      return isTranslatedRangePath(segments);
    default:
      return false;
  }
}

function isCanonicalReaderHref(value: unknown): value is QuranReaderHref {
  if (typeof value !== "string" || value === "") return false;
  if (
    hasUnsafeUrlCharacter(value) ||
    !hasValidPercentEncoding(value) ||
    hasEncodedControlCharacter(value) ||
    hasEmptyQueryOrFragment(value)
  ) {
    return false;
  }
  if (value.indexOf("#") !== value.lastIndexOf("#")) return false;

  const { pathname } = splitHref(value);
  return isReaderPathname(pathname);
}

function localizeReaderHref<const Locale extends UiLocale>(
  locale: Locale,
  quranHref: QuranReaderHref,
): LocalizedReaderHref<Locale> {
  if (locale === "en") {
    return quranHref as LocalizedReaderHref<Locale>;
  }
  const localized = localizeHref(quranHref, { locale });
  const sourceParts = splitHref(quranHref);
  const localizedParts = splitHref(localized);
  if (localizedParts.pathname !== `/${locale}${sourceParts.pathname}` || localizedParts.suffix !== sourceParts.suffix) {
    throw new Error(`Invalid localized reader href: ${localized}`);
  }
  return localized as LocalizedReaderHref<Locale>;
}

export function bookmarksPageHref(): "/bookmarks" {
  return "/bookmarks";
}

export function yoursPageHref(): "/yours" {
  return "/yours";
}

export function readerHrefFor<const Locale extends UiLocale>(
  locale: Locale,
  quranHref: string,
): LocalizedReaderHref<Locale> {
  assertUiLocale(locale);
  if (!isCanonicalReaderHref(quranHref)) {
    throw new TypeError(`Invalid canonical reader href: ${String(quranHref)}`);
  }
  return localizeReaderHref(locale, quranHref);
}
