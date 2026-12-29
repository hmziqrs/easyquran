import { JUZ_ALIASES, PAGE_ALIASES, SURAH_ALIASES } from "#lib/search/palette/aliases.js";
import { PaletteGroups } from "#lib/search/palette/groups.js";
import { hasKeyword, isBareNumber, rangeNumbers, referenceNumbers, type AyahRange } from "#lib/search/palette/query.js";
import {
  JUZ_COUNT,
  MUSHAF_PAGE_COUNT,
  SURAH_COUNT,
  ayahHref,
  juzHref,
  openVerse,
  pageHref,
  surahDetail,
  surahHref,
} from "#lib/search/palette/quran-nav.js";
import type { PaletteEntry, PaletteQuery, PaletteSource } from "#lib/search/palette/types.js";

const inRange = (n: number, max: number): boolean => Number.isInteger(n) && n >= 1 && n <= max;

function surahEntry(query: PaletteQuery, num: number, score: number): PaletteEntry | null {
  const surah = query.quranData.surahByNum(num);
  const href = surahHref(query.routeContext, query.quranData, num);
  if (!surah || !href) return null;
  return {
    id: `quran.reference:surah:${num}`,
    sourceId: quranReferenceSource.id,
    groupId: PaletteGroups.JumpTo.id,
    label: `${surah.num}. ${surah.name}`,
    detail: surahDetail(surah),
    arabic: surah.arabic,
    icon: "book",
    score,
    href,
    dedupeKey: `surah:${num}`,
  };
}

function ayahEntry(query: PaletteQuery, num: number, ayah: number): PaletteEntry | null {
  const surah = query.quranData.surahByNum(num);
  if (!surah || ayah > surah.ayahCount) return null;
  const href = ayahHref(query.routeContext, query.quranData, num, ayah);
  if (!href) return null;
  return {
    id: `quran.reference:ayah:${num}:${ayah}`,
    sourceId: quranReferenceSource.id,
    groupId: PaletteGroups.JumpTo.id,
    label: `${surah.name} ${num}:${ayah}`,
    detail: "Verse",
    arabic: surah.arabic,
    icon: "book",
    score: 1,
    href,
    run: openVerse(num),
    dedupeKey: `ayah:${num}:${ayah}`,
  };
}

function rangeEntry(query: PaletteQuery, range: AyahRange): PaletteEntry | null {
  const { quranData } = query;
  const start = quranData.surahByNum(range.startSurah);
  const end = quranData.surahByNum(range.endSurah);
  if (!start || !end || range.endAyah < 1 || range.endAyah > end.ayahCount) return null;
  const from = quranData.globalIndexOf(range.startSurah, range.startAyah);
  const to = quranData.globalIndexOf(range.endSurah, range.endAyah);
  if (from === undefined || to === undefined || to < from) return null;
  const href = ayahHref(query.routeContext, quranData, range.startSurah, range.startAyah);
  if (!href) return null;
  const tail = range.startSurah === range.endSurah ? `${range.endAyah}` : `${range.endSurah}:${range.endAyah}`;
  return {
    id: `quran.reference:range:${range.startSurah}:${range.startAyah}-${tail}`,
    sourceId: quranReferenceSource.id,
    groupId: PaletteGroups.JumpTo.id,
    label: `${start.name} ${range.startSurah}:${range.startAyah}-${tail}`,
    detail: "Verse range",
    arabic: start.arabic,
    icon: "book",
    score: 1,
    href,
    run: openVerse(range.startSurah),
    dedupeKey: `range:${range.startSurah}:${range.startAyah}-${tail}`,
  };
}

const juzEntry = (query: PaletteQuery, n: number, score: number): PaletteEntry => ({
  id: `quran.reference:juz:${n}`,
  sourceId: quranReferenceSource.id,
  groupId: PaletteGroups.JumpTo.id,
  label: `Juz ${n}`,
  detail: "Juz",
  icon: "rows",
  score,
  href: juzHref(query.routeContext, n),
  dedupeKey: `juz:${n}`,
});

const pageEntry = (query: PaletteQuery, n: number, score: number): PaletteEntry => ({
  id: `quran.reference:page:${n}`,
  sourceId: quranReferenceSource.id,
  groupId: PaletteGroups.JumpTo.id,
  label: `Page ${n}`,
  detail: "Mushaf page",
  icon: "rows",
  score,
  href: pageHref(query.routeContext, n),
  dedupeKey: `page:${n}`,
});

function referenceEntries(query: PaletteQuery, ref: { primary: number; secondary?: number }): (PaletteEntry | null)[] {
  const { parsed } = query;
  if (hasKeyword(parsed, SURAH_ALIASES)) {
    if (!inRange(ref.primary, SURAH_COUNT)) return [];
    return [
      ref.secondary === undefined ? surahEntry(query, ref.primary, 1) : ayahEntry(query, ref.primary, ref.secondary),
    ];
  }
  if (hasKeyword(parsed, JUZ_ALIASES)) {
    return inRange(ref.primary, JUZ_COUNT) ? [juzEntry(query, ref.primary, 1)] : [];
  }
  if (hasKeyword(parsed, PAGE_ALIASES)) {
    return inRange(ref.primary, MUSHAF_PAGE_COUNT) ? [pageEntry(query, ref.primary, 1)] : [];
  }
  if (parsed.keyword !== null) return [];
  if (ref.secondary !== undefined) {
    return inRange(ref.primary, SURAH_COUNT) ? [ayahEntry(query, ref.primary, ref.secondary)] : [];
  }
  if (!isBareNumber(parsed)) return [];
  const entries: (PaletteEntry | null)[] = [];
  if (inRange(ref.primary, SURAH_COUNT)) entries.push(surahEntry(query, ref.primary, 1));
  if (inRange(ref.primary, JUZ_COUNT)) entries.push(juzEntry(query, ref.primary, 0.9));
  if (inRange(ref.primary, MUSHAF_PAGE_COUNT)) entries.push(pageEntry(query, ref.primary, 0.8));
  return entries;
}

export const quranReferenceSource: PaletteSource = {
  id: "quran.reference",
  groups: [PaletteGroups.JumpTo],
  limit: 4,

  enabled: ({ parsed }) => parsed.numbers.length > 0,

  entries(query) {
    const { parsed } = query;
    const ref = referenceNumbers(parsed);
    if (!ref) return [];
    const range = rangeNumbers(parsed);
    if (range && (parsed.keyword === null || hasKeyword(parsed, SURAH_ALIASES))) {
      const entry = rangeEntry(query, range);
      return entry ? [entry] : [];
    }
    return referenceEntries(query, ref).filter((entry): entry is PaletteEntry => entry !== null);
  },
};
