import { hizbRange } from "#lib/data/mushaf-divisions.js";
import { RangeKind } from "#lib/data/quran-data.js";
import { translationIdFromSegments } from "#lib/data/quran.js";
import { snippetForSlug, SNIPPET_SLUG_SEGMENT } from "#lib/data/snippets.js";
import { TRANSLATION_BY_ID, type BakedTranslationMetadata } from "#lib/data/translations.js";
import { type UiDirection, type UiLocale } from "#lib/i18n/locales.js";
import { isTafsirTranslation } from "#lib/quran/text-marks.js";
import { QURAN_DATA } from "#lib/server/quran-data.js";

interface ReaderIndexRoute {
  readonly type: "index";
  readonly page: "juz" | "surah" | "pages";
}

export type ReaderRangeSegment = "page" | "juz" | "hizb";

interface ArabicReaderRoute {
  readonly type: "arabic";
  readonly cacheKind: "surah" | ReaderRangeSegment;
  readonly index: number;
}

interface TranslationReaderRoute {
  readonly type: "translation";
  readonly sourceId: string;
  readonly contentLanguage: string;
  readonly contentDirection: UiDirection;
  readonly cacheKind: "surah" | ReaderRangeSegment;
  readonly index: number;
}

interface SnippetReaderRoute {
  readonly type: "snippet";
  readonly slug: string;
}

interface TranslatedSnippetReaderRoute {
  readonly type: "translated-snippet";
  readonly sourceId: string;
  readonly contentLanguage: string;
  readonly contentDirection: UiDirection;
  readonly slug: string;
}

export type ParsedReaderRoute =
  | ReaderIndexRoute
  | ArabicReaderRoute
  | TranslationReaderRoute
  | SnippetReaderRoute
  | TranslatedSnippetReaderRoute;

const SURAH_SEGMENT = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/u;
const CONTENT_LANGUAGE_SEGMENT = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/u;
const TRANSLATOR_SEGMENT = /^[a-z0-9]+(?:[._-][a-z0-9]+)*$/u;
const POSITIVE_INTEGER = /^[1-9][0-9]*$/u;

export function localizedReaderLocale(pathname: string): UiLocale | null {
  return /^\/ar\/.+/u.test(pathname) ? "ar" : null;
}

function positiveInteger(value: string): number | null {
  if (!POSITIVE_INTEGER.test(value)) return null;
  const parsed = Number(value);
  return Number.isSafeInteger(parsed) ? parsed : null;
}

function translation(
  lang: string,
  translator: string,
): { sourceId: string; metadata: BakedTranslationMetadata } | null {
  if (!CONTENT_LANGUAGE_SEGMENT.test(lang) || !TRANSLATOR_SEGMENT.test(translator)) return null;
  const sourceId = translationIdFromSegments(lang, translator);
  const metadata = TRANSLATION_BY_ID.get(sourceId);
  if (!metadata) return null;
  if (isTafsirTranslation(sourceId)) return null;
  return { sourceId, metadata };
}

function surahRoute(slug: string): ArabicReaderRoute | null {
  const surah = QURAN_DATA.surahBySlug(slug);
  if (!surah) return null;
  return { type: "arabic", cacheKind: "surah", index: surah.num };
}

function translationSurahRoute(slug: string, lang: string, translator: string): TranslationReaderRoute | null {
  const surah = QURAN_DATA.surahBySlug(slug);
  const source = translation(lang, translator);
  if (!surah || !source) return null;
  return {
    type: "translation",
    sourceId: source.sourceId,
    contentLanguage: source.metadata.languageCode,
    contentDirection: source.metadata.direction,
    cacheKind: "surah",
    index: surah.num,
  };
}

function rangeRoute(segment: ReaderRangeSegment, value: string): ArabicReaderRoute | null {
  const index = positiveInteger(value);
  if (index === null || !rangeIndexInRange(segment, index)) return null;
  return { type: "arabic", cacheKind: segment, index };
}

function rangeKindFromSegment(segment: string): ReaderRangeSegment | null {
  if (segment === "page" || segment === "juz" || segment === "hizb") {
    return segment;
  }
  return null;
}

function rangeIndexInRange(segment: ReaderRangeSegment, index: number): boolean {
  if (segment === "page") return QURAN_DATA.rangeByIndex(RangeKind.Page, index) !== undefined;
  if (segment === "juz") return QURAN_DATA.rangeByIndex(RangeKind.Juz, index) !== undefined;
  return hizbRange(QURAN_DATA, index) !== undefined;
}

function translationRangeRoute(
  lang: string,
  translator: string,
  segment: ReaderRangeSegment,
  value: string,
): TranslationReaderRoute | null {
  const source = translation(lang, translator);
  const index = positiveInteger(value);
  if (!source || index === null || !rangeIndexInRange(segment, index)) return null;
  return {
    type: "translation",
    sourceId: source.sourceId,
    contentLanguage: source.metadata.languageCode,
    contentDirection: source.metadata.direction,
    cacheKind: segment,
    index,
  };
}

function snippetRoute(slug: string): SnippetReaderRoute | null {
  if (!SNIPPET_SLUG_SEGMENT.test(slug) || !snippetForSlug(slug)) return null;
  return { type: "snippet", slug };
}

function translatedSnippetRoute(lang: string, translator: string, slug: string): TranslatedSnippetReaderRoute | null {
  const source = translation(lang, translator);
  if (!source) return null;
  const arabic = snippetRoute(slug);
  if (!arabic) return null;
  return {
    type: "translated-snippet",
    sourceId: source.sourceId,
    contentLanguage: source.metadata.languageCode,
    contentDirection: source.metadata.direction,
    slug: arabic.slug,
  };
}

const INDEX_ROUTES: Readonly<Record<string, ReaderIndexRoute>> = {
  "/juz": { type: "index", page: "juz" },
  "/surah": { type: "index", page: "surah" },
  "/pages": { type: "index", page: "pages" },
};

function matchTranslatedPath(pathname: string): ParsedReaderRoute | null {
  const transSurah = /^\/([^/]+)\/t\/([^/]+)\/([^/]+)$/u.exec(pathname);
  if (transSurah?.[1] && transSurah[2] && transSurah[3]) {
    return translationSurahRoute(transSurah[1], transSurah[2], transSurah[3]);
  }
  const transSnippet = /^\/t\/([^/]+)\/([^/]+)\/azkar\/([^/]+)$/u.exec(pathname);
  if (transSnippet?.[1] && transSnippet[2] && transSnippet[3]) {
    return translatedSnippetRoute(transSnippet[1], transSnippet[2], transSnippet[3]);
  }
  const transRange = /^\/t\/([^/]+)\/([^/]+)\/(page|juz|hizb)\/([^/]+)$/u.exec(pathname);
  if (transRange?.[1] && transRange[2] && transRange[3] && transRange[4]) {
    const kind = rangeKindFromSegment(transRange[3]);
    return kind ? translationRangeRoute(transRange[1], transRange[2], kind, transRange[4]) : null;
  }
  return null;
}

export function parseReaderPath(pathname: string): ParsedReaderRoute | null {
  if (pathname.length > 256 || pathname.includes("%") || pathname.includes("//")) return null;
  const indexRoute = INDEX_ROUTES[pathname];
  if (indexRoute) return indexRoute;
  if (pathname.includes("/t/") || pathname.startsWith("/t/")) return matchTranslatedPath(pathname);

  const snippet = /^\/azkar\/([^/]+)$/u.exec(pathname);
  if (snippet?.[1]) return snippetRoute(snippet[1]);

  const range = /^\/(page|juz|hizb)\/([^/]+)$/u.exec(pathname);
  if (range?.[1] && range[2]) {
    const kind = rangeKindFromSegment(range[1]);
    return kind ? rangeRoute(kind, range[2]) : null;
  }

  const surah = /^\/([^/]+)$/u.exec(pathname);
  return surah?.[1] ? surahRoute(surah[1]) : null;
}

export interface SurahLocalRedirectTarget {
  path: string;
  fragment: string;
}

const ARABIC_SURAH_LOCAL_PAGE = /^\/([^/]+)\/page\/([1-9][0-9]*)$/u;
const TRANSLATED_SURAH_LOCAL_PAGE = /^\/([^/]+)\/t\/([^/]+)\/([^/]+)\/page\/([1-9][0-9]*)$/u;

export function surahLocalRedirectTarget(pathname: string): SurahLocalRedirectTarget | null {
  const translated = TRANSLATED_SURAH_LOCAL_PAGE.exec(pathname);
  const arabic = translated ? null : ARABIC_SURAH_LOCAL_PAGE.exec(pathname);
  const match = translated ?? arabic;
  const slug = match?.[1];
  if (!match || !slug) return null;
  const surah = QURAN_DATA.surahBySlug(slug);
  if (!surah) return null;

  let path: string;
  let localPageValue: string | undefined;
  if (translated) {
    const lang = match[2];
    const translator = match[3];
    if (!lang || !translator || !translation(lang, translator)) return null;
    path = `/${surah.slug}/t/${lang}/${translator}`;
    localPageValue = match[4];
  } else {
    path = `/${surah.slug}`;
    localPageValue = match[2];
  }
  if (!localPageValue) return null;

  const localPage = Number(localPageValue);
  if (localPage === 1) return { path, fragment: "" };
  const page = QURAN_DATA.surahLocalPage(surah.num, localPage);
  if (!page) return null;
  return { path, fragment: `#ayah-${surah.num}-${page.startAyah}` };
}

const ARABIC_RUB = /^\/rub\/([1-9][0-9]*)(\.md)?$/u;
const TRANSLATED_RUB = /^\/t\/([^/]+)\/([^/]+)\/rub\/([1-9][0-9]*)(\.md)?$/u;

function parseRubMatch(pathname: string): {
  index: number;
  markdown: boolean;
  lang: string | undefined;
  translator: string | undefined;
} | null {
  const translated = TRANSLATED_RUB.exec(pathname);
  if (translated) {
    return {
      index: Number(translated[3]),
      markdown: translated[4] !== undefined,
      lang: translated[1],
      translator: translated[2],
    };
  }
  const arabic = ARABIC_RUB.exec(pathname);
  if (!arabic) return null;
  return { index: Number(arabic[1]), markdown: arabic[2] !== undefined, lang: undefined, translator: undefined };
}

export function rubRedirectTarget(pathname: string): SurahLocalRedirectTarget | null {
  const parsed = parseRubMatch(pathname);
  if (!parsed) return null;
  const quarter = QURAN_DATA.rangeByIndex(RangeKind.HizbQuarter, parsed.index);
  if (!quarter) return null;
  const [surahNum, ayah] = quarter.first.split(":").map(Number);
  const surah = surahNum === undefined ? undefined : QURAN_DATA.surahByNum(surahNum);
  if (!surah || ayah === undefined) return null;

  let path = `/${surah.slug}`;
  if (parsed.lang !== undefined || parsed.translator !== undefined) {
    if (!parsed.lang || !parsed.translator || !translation(parsed.lang, parsed.translator)) {
      return null;
    }
    path = `/${surah.slug}/t/${parsed.lang}/${parsed.translator}`;
  }
  if (parsed.markdown) return { path: `${path}.md`, fragment: "" };
  return { path, fragment: ayah === 1 ? "" : `#ayah-${surah.num}-${ayah}` };
}

export interface TafsirRedirectTarget {
  readonly path: string;
  readonly moreId: string;
  readonly fragment?: string;
}

const TRANSLATED_SURAH = /^\/([^/]+)\/t\/([^/]+)\/([^/]+)$/u;
const TRANSLATED_RANGE = /^\/t\/([^/]+)\/([^/]+)\/(page|juz|hizb)\/([1-9][0-9]*)$/u;
const TRANSLATED_SNIPPET = /^\/t\/([^/]+)\/([^/]+)\/azkar\/([^/]+)$/u;

function tafsirSourceId(lang: string, translator: string): string | null {
  if (!CONTENT_LANGUAGE_SEGMENT.test(lang) || !TRANSLATOR_SEGMENT.test(translator)) return null;
  const sourceId = translationIdFromSegments(lang, translator);
  return isTafsirTranslation(sourceId) && TRANSLATION_BY_ID.has(sourceId) ? sourceId : null;
}

function tafsirRangeRedirect(pathname: string): TafsirRedirectTarget | null {
  const range = TRANSLATED_RANGE.exec(pathname);
  if (!range?.[1] || !range[2] || !range[3] || !range[4]) return null;
  const moreId = tafsirSourceId(range[1], range[2]);
  const kind = rangeKindFromSegment(range[3]);
  const index = positiveInteger(range[4]);
  if (!moreId || !kind || index === null || !rangeIndexInRange(kind, index)) return null;
  return { path: `/${range[3]}/${range[4]}`, moreId };
}

function tafsirLocalPageRedirect(pathname: string): TafsirRedirectTarget | null {
  const localPage = TRANSLATED_SURAH_LOCAL_PAGE.exec(pathname);
  if (!localPage?.[1] || !localPage[2] || !localPage[3] || !localPage[4]) return null;
  const moreId = tafsirSourceId(localPage[2], localPage[3]);
  const surah = moreId ? QURAN_DATA.surahBySlug(localPage[1]) : undefined;
  if (!moreId || !surah) return null;
  const pageNumber = Number(localPage[4]);
  if (pageNumber === 1) return { path: `/${surah.slug}`, moreId };
  const spread = QURAN_DATA.surahLocalPage(surah.num, pageNumber);
  if (!spread) return null;
  return { path: `/${surah.slug}`, moreId, fragment: `#ayah-${surah.num}-${spread.startAyah}` };
}

function tafsirSnippetOrSurahRedirect(pathname: string): TafsirRedirectTarget | null {
  const snippet = TRANSLATED_SNIPPET.exec(pathname);
  if (snippet?.[1] && snippet[2] && snippet[3]) {
    const moreId = tafsirSourceId(snippet[1], snippet[2]);
    const arabic = moreId ? snippetRoute(snippet[3]) : null;
    return moreId && arabic ? { path: `/azkar/${arabic.slug}`, moreId } : null;
  }
  const surah = TRANSLATED_SURAH.exec(pathname);
  if (surah?.[1] && surah[2] && surah[3]) {
    const moreId = tafsirSourceId(surah[2], surah[3]);
    return moreId && QURAN_DATA.surahBySlug(surah[1]) ? { path: `/${surah[1]}`, moreId } : null;
  }
  return null;
}

export function tafsirRedirectTarget(pathname: string): TafsirRedirectTarget | null {
  return tafsirRangeRedirect(pathname) ?? tafsirLocalPageRedirect(pathname) ?? tafsirSnippetOrSurahRedirect(pathname);
}

function requiredParam(params: Record<string, string | undefined>, name: string, pattern: RegExp): string | null {
  const value = params[name];
  return value && pattern.test(value) ? value : null;
}

const ROUTE_BUILDERS: Readonly<
  Record<
    string,
    (p: {
      surah: string | null;
      lang: string | null;
      translator: string | null;
      n: string | null;
      slug: string | null;
    }) => string | null
  >
> = {
  "/juz": () => "/juz",
  "/surah": () => "/surah",
  "/pages": () => "/pages",
  "/[surah]": (p) => (p.surah ? `/${p.surah}` : null),
  "/page/[n]": (p) => (p.n ? `/page/${p.n}` : null),
  "/juz/[n]": (p) => (p.n ? `/juz/${p.n}` : null),
  "/hizb/[n]": (p) => (p.n ? `/hizb/${p.n}` : null),
  "/azkar/[slug]": (p) => (p.slug ? `/azkar/${p.slug}` : null),
  "/[surah]/t/[lang]/[translator]": (p) =>
    p.surah && p.lang && p.translator ? `/${p.surah}/t/${p.lang}/${p.translator}` : null,
  "/t/[lang]/[translator]/azkar/[slug]": (p) =>
    p.lang && p.translator && p.slug ? `/t/${p.lang}/${p.translator}/azkar/${p.slug}` : null,
  "/t/[lang]/[translator]/page/[n]": (p) =>
    p.lang && p.translator && p.n ? `/t/${p.lang}/${p.translator}/page/${p.n}` : null,
  "/t/[lang]/[translator]/juz/[n]": (p) =>
    p.lang && p.translator && p.n ? `/t/${p.lang}/${p.translator}/juz/${p.n}` : null,
  "/t/[lang]/[translator]/hizb/[n]": (p) =>
    p.lang && p.translator && p.n ? `/t/${p.lang}/${p.translator}/hizb/${p.n}` : null,
};

export function parseReaderRoute(
  routeId: string | null,
  params: Record<string, string | undefined>,
): ParsedReaderRoute | null {
  const group = "/(application)";
  if (!routeId?.startsWith(`${group}/`)) return null;
  const routePattern = routeId
    .slice(group.length)
    .replace(/\[([a-z]+)(?:=[^\]]+)?\]/giu, "[$1]")
    .replace(/\.md$/u, "");
  const builder = ROUTE_BUILDERS[routePattern];
  if (!builder) return null;
  const path = builder({
    surah: requiredParam(params, "surah", SURAH_SEGMENT),
    lang: requiredParam(params, "lang", CONTENT_LANGUAGE_SEGMENT),
    translator: requiredParam(params, "translator", TRANSLATOR_SEGMENT),
    n: requiredParam(params, "n", POSITIVE_INTEGER),
    slug: requiredParam(params, "slug", SNIPPET_SLUG_SEGMENT),
  });
  return path ? parseReaderPath(path) : null;
}
