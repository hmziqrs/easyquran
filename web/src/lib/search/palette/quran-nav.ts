import type { Path } from "$app/types";

import type { QuranData } from "#lib/data/quran-data.js";
import {
  globalPagePathFor,
  juzPathFor,
  surahAyahPathFor,
  surahPathFor,
  type SurahRouteContext,
} from "#lib/data/quran.js";
import { markEntry } from "#lib/sessions/entry.js";
import { reader } from "#lib/stores/reader.svelte.js";

export const JUZ_COUNT = 30;
export const MUSHAF_PAGE_COUNT = 604;
export const SURAH_COUNT = 114;

export const juzHref = (ctx: SurahRouteContext, n: number): Path => juzPathFor(ctx, n);

export const pageHref = (ctx: SurahRouteContext, n: number): Path => globalPagePathFor(ctx, n);

export function surahHref(ctx: SurahRouteContext, quranData: QuranData, surah: number): Path | null {
  const entry = quranData.surahByNum(surah);
  return entry ? surahPathFor(ctx, entry) : null;
}

export function ayahHref(ctx: SurahRouteContext, quranData: QuranData, surah: number, ayah: number): Path | null {
  const entry = quranData.surahByNum(surah);
  if (!entry) return null;
  if (!quranData.surahLocalPageForAyah(surah, ayah)) return null;
  return surahAyahPathFor(ctx, entry, ayah);
}

export const openVerse =
  (surah: number): (() => void) =>
  () => {
    markEntry({ origin: "search", exact: true });
    reader.openVerse(surah);
  };

export const surahDetail = (surah: { transliteration: string; meaning: string; ayahCount: number }): string =>
  `${surah.transliteration} · ${surah.meaning} · ${surah.ayahCount} verses`;
