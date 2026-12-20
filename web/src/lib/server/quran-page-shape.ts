import { error } from "@sveltejs/kit";

import { hizbRange, positionForGlobal } from "#lib/data/mushaf-divisions.js";
import { RangeKind, SURAH_COUNT } from "#lib/data/quran-data.js";
import type {
  Ayah,
  CatalogEntry,
  MushafPageLink,
  RangeEntry,
  RangePageData,
  RangeRouteKind,
  SurahLink,
  SurahNormalization,
} from "#lib/data/quran-types.js";
import { QURAN_DATA, toSurahLink } from "#lib/server/quran-data.js";

export interface SurahRouteNav {
  previousPage: MushafPageLink | null;
  nextPage: MushafPageLink | null;
  previousSurah: SurahLink | null;
  nextSurah: SurahLink | null;
}

function surahLinkAt(num: number): SurahLink | null {
  if (num < 1 || num > SURAH_COUNT) return null;
  const entry = QURAN_DATA.surahByNum(num);
  return entry ? toSurahLink(entry) : null;
}

function mushafPageLink(globalPage: number): MushafPageLink | null {
  if (globalPage < 1 || globalPage > QURAN_DATA.rangeCount(RangeKind.Page)) return null;
  return { globalPage };
}

export function surahRouteNav(surah: CatalogEntry, pageGlobalPage: number): SurahRouteNav {
  return {
    previousPage: mushafPageLink(pageGlobalPage - 1),
    nextPage: mushafPageLink(pageGlobalPage + 1),
    previousSurah: surahLinkAt(surah.num - 1),
    nextSurah: surahLinkAt(surah.num + 1),
  };
}

function rangeKindFor(kind: RangeRouteKind): RangeKind {
  if (kind === "juz") return RangeKind.Juz;
  if (kind === "page") return RangeKind.Page;
  return RangeKind.HizbQuarter;
}

function rangeLabel(kind: RangeRouteKind, index: number): string {
  if (kind === "juz") return `Juz ${index}`;
  if (kind === "page") return `Page ${index}`;
  return `Hizb ${index}`;
}

export function requireRangeEntry(kind: RangeRouteKind, index: number): RangeEntry {
  const entry = kind === "hizb" ? hizbRange(QURAN_DATA, index) : QURAN_DATA.rangeByIndex(rangeKindFor(kind), index);
  if (!entry) error(404, `Unknown ${kind}: ${index}`);
  return entry;
}

export function toRangePageData(
  kind: RangeRouteKind,
  index: number,
  entry: RangeEntry,
  ayahs: Ayah[],
  normalizations: SurahNormalization[],
): RangePageData {
  const surahNums = new Set(ayahs.map((ayah) => ayah.surah));
  const { globalPage, juz, hizb } = positionForGlobal(QURAN_DATA, entry.startGlobal);
  return {
    kind,
    index,
    label: rangeLabel(kind, index),
    startGlobal: entry.startGlobal,
    endGlobal: entry.endGlobal,
    first: entry.first,
    last: entry.last,
    globalPage,
    juz,
    hizb,
    ayahs,
    normalizations,
    surahs: [...surahNums].flatMap((num) => surahLinkAt(num) ?? []),
  };
}
