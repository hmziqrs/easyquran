import type { QuranData } from "#lib/data/quran-data.js";

export interface SurahIndexRow {
  num: number;
  slug: string;
  name: string;
  arabic: string;
  transliteration: string;
  meaning: string;
  place: "meccan" | "medinan";
  ayahCount: number;
}

export function surahRows(quran: QuranData): SurahIndexRow[] {
  return quran.surahs.map((surah) => ({
    num: surah.num,
    slug: surah.slug,
    name: surah.name,
    arabic: surah.arabic,
    transliteration: surah.transliteration,
    meaning: surah.meaning,
    place: surah.place,
    ayahCount: surah.ayahCount,
  }));
}
