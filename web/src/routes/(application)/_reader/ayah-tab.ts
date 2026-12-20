import type { QuranData } from "#lib/data/quran-data.js";
import type { CatalogEntry } from "#lib/data/quran-types.js";

export function ayahTabSurah(
  quranData: QuranData,
  params: Record<string, string | undefined>,
  readerCurrent: number,
): CatalogEntry {
  const slug = params.surah;
  if (slug) {
    const fromRoute = quranData.surahBySlug(slug);
    if (fromRoute) return fromRoute;
  }
  const fallback = quranData.surahs[0];
  if (!fallback) {
    throw new Error("Quran catalog is empty");
  }
  return quranData.surahByNum(readerCurrent) ?? fallback;
}
