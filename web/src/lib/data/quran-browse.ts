import type { CatalogEntry } from "#lib/data/quran-types.js";

export const SurahSort = {
  Mushaf: "mushaf",
  Revelation: "revelation",
} as const;
export type SurahSort = (typeof SurahSort)[keyof typeof SurahSort];

export function surahsInRevelationOrder(surahs: readonly CatalogEntry[]): CatalogEntry[] {
  return surahs.toSorted((a, b) => a.revelationOrder - b.revelationOrder || a.num - b.num);
}

export function surahsInSortOrder(
  surahs: readonly CatalogEntry[],
  sort: SurahSort,
): readonly CatalogEntry[] {
  if (sort === SurahSort.Revelation) return surahsInRevelationOrder(surahs);
  return surahs;
}
