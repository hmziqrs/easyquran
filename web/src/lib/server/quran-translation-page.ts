import { INTERNAL_QURAN_API_BASE, INTERNAL_QURAN_API_TOKEN } from "$app/env/private";
import { error } from "@sveltejs/kit";

import { QURAN } from "#lib/config/site.js";
import { hizbOfPage, juzOfPage } from "#lib/data/mushaf-divisions.js";
import type {
  Ayah,
  CatalogEntry,
  QuranRangeText,
  RangePageData,
  RangeRouteKind,
  SurahLocalPageData,
  SurahRouteData,
  SurahNormalization,
  TranslationDirection,
} from "#lib/data/quran-types.js";
import { OpenerKind, OpenerPackaging, QuranScript } from "#lib/data/quran-types.js";
import { translationIdFromSegments } from "#lib/data/quran.js";
import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
import { FetchHttpError, FetchTimeoutError, MalformedDataError, RANGE_CHUNK_TIMEOUT_MS } from "#lib/quran/fetch.js";
import { fetchRangeChunks, type RangeJsonFetcher } from "#lib/quran/range-fetch.js";
import { isTafsirTranslation } from "#lib/quran/text-marks.js";
import { decodeTranslationRangeText, type AyahCoordinateValidator } from "#lib/quran/wire.js";
import { QURAN_DATA, toSurahRenderMetadata } from "#lib/server/quran-data.js";
import { requireRangeEntry, surahRouteNav, toRangePageData } from "#lib/server/quran-page-shape.js";
import { getCachedTranslationRange } from "#lib/server/translation-range-cache.js";

export type TranslationFetcher = (url: string, init?: RequestInit) => Promise<Response>;

function requireApiBase(): string {
  const internal = (INTERNAL_QURAN_API_BASE ?? "").replace(/\/+$/, "");
  if (internal) return internal;
  if (process.env.NODE_ENV === "production") {
    throw new Error("[quran-translation] INTERNAL_QURAN_API_BASE not configured");
  }
  const base = QURAN.apiBase.replace(/\/+$/, "");
  if (!base) {
    throw new Error("[quran-translation] INTERNAL_QURAN_API_BASE or PUBLIC_QURAN_API_BASE not configured");
  }
  return base;
}

function warnDegraded(stage: string, sourceId: string, reason: string): void {
  void stage;
  void sourceId;
  void reason;
}

export function markdownRenderFetcher(fetcher: TranslationFetcher): TranslationFetcher {
  return (url, init) => {
    const headers = new Headers(init?.headers);
    headers.set("x-eq-render-class", "md");
    return fetcher(url, { ...init, headers });
  };
}

function prepareRequestHeaders(
  init: RequestInit | undefined,
  internalToken: string | undefined,
  usingInternal: boolean,
): Headers {
  const headers = new Headers(init?.headers);
  if (!headers.has("x-eq-render-class")) headers.set("x-eq-render-class", "html");
  if (internalToken && usingInternal) headers.set("x-easyquran-internal-token", internalToken);
  return headers;
}

function serverJsonFetcher(fetcher: TranslationFetcher): RangeJsonFetcher {
  const internalToken = INTERNAL_QURAN_API_TOKEN;
  const usingInternal = Boolean(INTERNAL_QURAN_API_BASE);
  return async (url, init) => {
    const ctrl = new AbortController();
    const external = init?.signal;
    const onAbort = (): void => ctrl.abort();
    if (external?.aborted) ctrl.abort();
    else external?.addEventListener("abort", onAbort, { once: true });
    const timer = setTimeout(() => ctrl.abort(), init?.timeout ?? RANGE_CHUNK_TIMEOUT_MS);
    try {
      const headers = prepareRequestHeaders(init, internalToken, usingInternal);
      const res = await fetcher(url, { ...init, headers, signal: ctrl.signal });
      if (!res.ok) throw new FetchHttpError(res.status);
      const payload: unknown = await res.json();
      return payload as ReturnType<RangeJsonFetcher> extends Promise<infer R> ? R : never;
    } catch (e) {
      if (e instanceof DOMException && e.name === "AbortError") {
        throw external?.aborted ? e : new FetchTimeoutError();
      }
      throw e;
    } finally {
      clearTimeout(timer);
      external?.removeEventListener("abort", onAbort);
    }
  };
}

const validateServerCoordinate: AyahCoordinateValidator = (globalIndex, surah, ayah) =>
  QURAN_DATA.globalIndexOf(surah, ayah) === globalIndex;

async function fetchTranslationRange(
  sourceId: string,
  from: number,
  to: number,
  fetcher: TranslationFetcher,
): Promise<QuranRangeText> {
  try {
    return await getCachedTranslationRange(sourceId, from, to, () =>
      fetchRangeChunks({
        base: requireApiBase(),
        source: sourceId,
        from,
        to,
        decode: (raw) => decodeTranslationRangeText(raw, validateServerCoordinate),
        fetchImpl: serverJsonFetcher(fetcher),
      }),
    );
  } catch (e) {
    if (e instanceof MalformedDataError) {
      throw new Error(`[quran-translation] malformed range for ${sourceId} ${from}-${to}`);
    }
    if (e instanceof FetchHttpError) {
      throw new Error(`[quran-translation] api ${e.status} for ${sourceId}/range ${from}-${to}`);
    }
    if (e instanceof FetchTimeoutError) {
      throw new Error(`[quran-translation] api timeout for ${sourceId}/range ${from}-${to}`);
    }
    throw e;
  }
}

function requireTranslationSource(sourceId: string, lang: string, translator: string): void {
  if (!TRANSLATION_CATALOGUE_BY_ID.has(sourceId) || isTafsirTranslation(sourceId)) {
    error(404, `Unknown translation: ${lang}.${translator}`);
  }
}

function normalizeForSurah(range: QuranRangeText, surah: CatalogEntry): SurahNormalization {
  const normalization = range.normalizations.find((value) => value.surah === surah.num);
  if (!normalization || range.ayahs.length === 0 || range.ayahs.some((ayah) => ayah.surah !== surah.num)) {
    throw new Error(`[quran-translation] range does not cover Surah ${surah.num} contiguously`);
  }
  return normalization;
}

function degradedTranslationNormalization(surahNum: number, sourceId: string): SurahNormalization {
  return {
    openerEndScalar: 0,
    bodyStartScalar: 0,
    surah: surahNum,
    sourceId,
    script: QuranScript.Translation,
    sourceProfile: "",
    packaging: OpenerPackaging.Absent,
    openerKind: OpenerKind.None,
    openerText: null,
  };
}

export async function loadTranslationSurahRouteData(
  surah: CatalogEntry,
  localPage: number,
  lang: string,
  translator: string,
  fetcher: TranslationFetcher,
): Promise<SurahRouteData | undefined> {
  const page = QURAN_DATA.surahLocalPage(surah.num, localPage);
  if (!page) return undefined;
  const sourceId = translationIdFromSegments(lang, translator);
  requireTranslationSource(sourceId, lang, translator);
  let ayahs: Ayah[];
  let normalization: SurahNormalization;
  let range: QuranRangeText | null;
  try {
    range = await fetchTranslationRange(sourceId, page.startGlobal, page.endGlobal, fetcher);
  } catch (e) {
    warnDegraded("surah page", sourceId, e instanceof Error ? e.name : "unknown");
    range = null;
  }
  if (range) {
    normalization = normalizeForSurah(range, surah);
    ayahs = range.ayahs;
  } else {
    normalization = degradedTranslationNormalization(surah.num, sourceId);
    ayahs = [];
  }
  const pageCount = QURAN_DATA.surahLocalPageCount(surah.num);
  const pageData: SurahLocalPageData = {
    surah: toSurahRenderMetadata(surah),
    page,
    pageCount,
    ayahs,
    normalization,
  };
  return {
    pageData,
    ...surahRouteNav(surah, page.globalPage),
    juz: juzOfPage(QURAN_DATA, page.startGlobal),
    hizb: hizbOfPage(QURAN_DATA, page.startGlobal),
  };
}

export async function loadTranslationRangeData(
  kind: RangeRouteKind,
  index: number,
  lang: string,
  translator: string,
  fetcher: TranslationFetcher,
): Promise<RangePageData> {
  const entry = requireRangeEntry(kind, index);
  const sourceId = translationIdFromSegments(lang, translator);
  requireTranslationSource(sourceId, lang, translator);
  let ayahs: Ayah[];
  let normalizations: SurahNormalization[];
  try {
    const source = await fetchTranslationRange(sourceId, entry.startGlobal, entry.endGlobal, fetcher);
    ayahs = source.ayahs;
    normalizations = source.normalizations;
  } catch (e) {
    warnDegraded(`range ${kind} ${index}`, sourceId, e instanceof Error ? e.name : "unknown");
    ayahs = [];
    normalizations = [];
  }
  return toRangePageData(kind, index, entry, ayahs, normalizations);
}

export interface TranslationSnippetGroup {
  readonly surah: number;
  readonly ayahStart: number;
  readonly ayahEnd: number;
  readonly ayahs: readonly Ayah[];
}

export interface TranslationSnippetPageData {
  readonly sourceId: string;
  readonly languageCode: string;
  readonly direction: TranslationDirection;
  readonly translationName: string;
  readonly groups: readonly TranslationSnippetGroup[];
}

export async function loadTranslationSnippetData(
  refs: readonly { surah: number; ayahStart: number; ayahEnd: number }[],
  lang: string,
  translator: string,
  fetcher: TranslationFetcher,
): Promise<TranslationSnippetPageData> {
  const sourceId = translationIdFromSegments(lang, translator);
  requireTranslationSource(sourceId, lang, translator);
  const catalogue = TRANSLATION_CATALOGUE_BY_ID.get(sourceId);
  if (!catalogue) error(500, `Catalogue miss for ${sourceId}`);
  const groups = await Promise.all(
    refs.map(async (ref) => {
      const start = QURAN_DATA.globalIndexOf(ref.surah, ref.ayahStart);
      const end = QURAN_DATA.globalIndexOf(ref.surah, ref.ayahEnd);
      if (start === undefined || end === undefined || end < start) {
        error(500, `Invalid snippet ref: ${ref.surah}:${ref.ayahStart}-${ref.ayahEnd}`);
      }
      let ayahs: Ayah[] = [];
      try {
        ayahs = (await fetchTranslationRange(sourceId, start, end, fetcher)).ayahs;
      } catch (e) {
        warnDegraded(`snippet ${ref.surah}:${ref.ayahStart}`, sourceId, e instanceof Error ? e.name : "unknown");
        ayahs = [];
      }
      return { surah: ref.surah, ayahStart: ref.ayahStart, ayahEnd: ref.ayahEnd, ayahs };
    }),
  );
  return {
    sourceId,
    languageCode: catalogue.languageCode,
    direction: catalogue.direction,
    translationName: catalogue.name,
    groups,
  };
}
