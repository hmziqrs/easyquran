import type { CatalogEntry } from "#lib/data/quran-types.js";
import { makeTranslitScorer, surahTranslitKeys, type TranslitKey } from "#lib/quran/search/translit.js";
import { splitPlaceToken } from "#lib/search/nav/match.js";

import { SURAH_ALIASES } from "#lib/search/palette/aliases.js";
import { PaletteGroups } from "#lib/search/palette/groups.js";
import { arabicTermsFor, referenceNumbers, stripTrailingRef, termsFor } from "#lib/search/palette/query.js";
import { ayahHref, openVerse, surahDetail, surahHref } from "#lib/search/palette/quran-nav.js";
import { byScore, scoreArabic, scoreFields } from "#lib/search/palette/scoring.js";
import { surahAliasKeys } from "#lib/search/palette/surah-aliases.js";
import type { PaletteEntry, PaletteQuery, PaletteSource } from "#lib/search/palette/types.js";

const SOURCE_ID = "quran.surahs";

const IDLE_SUGGESTIONS = 5;

function keysFor(keyTable: readonly (readonly TranslitKey[])[], surahNum: number): readonly TranslitKey[] {
  const fieldKeys = keyTable[surahNum - 1];
  if (!fieldKeys) return [];
  const aliases = surahAliasKeys(surahNum);
  return aliases.length === 0 ? fieldKeys : [...fieldKeys, ...aliases];
}

function rank(
  surahs: readonly CatalogEntry[],
  needle: string,
  arabicNeedle: string,
): { surah: CatalogEntry; score: number }[] {
  const scorer = makeTranslitScorer(needle);
  const keyTable = surahTranslitKeys(surahs);
  const scored: { surah: CatalogEntry; score: number }[] = [];
  for (const surah of surahs) {
    const translit = scorer ? scorer(keysFor(keyTable, surah.num)) : 0;
    const score = Math.max(
      scoreFields([surah.name, surah.transliteration, surah.meaning, surah.slug], needle),
      scoreArabic(surah.arabicPlain, arabicNeedle),
      translit,
    );
    if (score > 0) scored.push({ surah, score });
  }
  return byScore(scored, (a, b) => a.surah.num - b.surah.num);
}

function surahEntry(query: PaletteQuery, surah: CatalogEntry, score: number): PaletteEntry | null {
  const href = surahHref(query.routeContext, query.quranData, surah.num);
  if (!href) return null;
  return {
    id: `${SOURCE_ID}:surah:${surah.num}`,
    sourceId: SOURCE_ID,
    groupId: PaletteGroups.Surahs.id,
    label: `${surah.num}. ${surah.name}`,
    detail: surahDetail(surah),
    arabic: surah.arabic,
    icon: "book",
    score,
    href,
    dedupeKey: `surah:${surah.num}`,
  };
}

function namedAyahEntry(query: PaletteQuery, surah: CatalogEntry, ayah: number): PaletteEntry | null {
  if (ayah > surah.ayahCount) return null;
  const href = ayahHref(query.routeContext, query.quranData, surah.num, ayah);
  if (!href) return null;
  return {
    id: `${SOURCE_ID}:ayah:${surah.num}:${ayah}`,
    sourceId: SOURCE_ID,
    groupId: PaletteGroups.JumpTo.id,
    label: `${surah.name} ${surah.num}:${ayah}`,
    detail: "Verse",
    arabic: surah.arabic,
    icon: "book",
    score: 1,
    href,
    run: openVerse(surah.num),
    dedupeKey: `ayah:${surah.num}:${ayah}`,
  };
}

export const quranSurahsSource: PaletteSource = {
  id: SOURCE_ID,
  groups: [PaletteGroups.Surahs, PaletteGroups.JumpTo],
  limit: 7,

  entries(query) {
    const { parsed, quranData } = query;

    if (parsed.isEmpty) {
      return quranData.surahs
        .slice(0, IDLE_SUGGESTIONS)
        .map((surah) => surahEntry(query, surah, 0))
        .filter((entry): entry is PaletteEntry => entry !== null);
    }

    const base = termsFor(parsed, SURAH_ALIASES);
    const placed = splitPlaceToken(base);
    const needle = stripTrailingRef(placed.text);
    const place = placed.place;

    if (place !== null && needle.length === 0) {
      return quranData.surahs
        .filter((surah) => surah.place === place)
        .slice(0, this.limit ?? 7)
        .map((surah) => surahEntry(query, surah, 0))
        .filter((entry): entry is PaletteEntry => entry !== null);
    }

    if (needle.length === 0) return [];

    const arabicBase = splitPlaceToken(arabicTermsFor(parsed, SURAH_ALIASES)).text;
    const arabicNeedle = stripTrailingRef(arabicBase);
    let ranked = rank(quranData.surahs, needle, arabicNeedle);
    if (place !== null) ranked = ranked.filter(({ surah }) => surah.place === place);
    if (ranked.length === 0) return [];

    const entries: (PaletteEntry | null)[] = [];

    const ref = placed.text === needle ? null : referenceNumbers(parsed);
    const top = ranked[0];
    if (ref && ref.secondary === undefined && top) {
      entries.push(namedAyahEntry(query, top.surah, ref.primary));
    }

    for (const { surah, score } of ranked) entries.push(surahEntry(query, surah, score));
    return entries.filter((entry): entry is PaletteEntry => entry !== null);
  },
};
