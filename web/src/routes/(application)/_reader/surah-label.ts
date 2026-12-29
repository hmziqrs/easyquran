import type { CatalogEntry, Place } from "#lib/data/quran-types.js";
import type { ReaderUiCopy } from "#lib/i18n/reader-copy.js";
import type { SearchCopy } from "#lib/i18n/search-copy.js";

export function placeLabel(copy: SearchCopy, place: Place): string {
  if (place === "medinan") return copy.navPlaceMedinan;
  return copy.navPlaceMeccan;
}

export function surahSummary(
  copy: ReaderUiCopy,
  searchCopy: SearchCopy,
  surah: Pick<CatalogEntry, "place" | "ayahCount">,
): string {
  return `${placeLabel(searchCopy, surah.place)} · ${copy.index.ayahCount(surah.ayahCount)}`;
}
