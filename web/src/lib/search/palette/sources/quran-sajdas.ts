import { matchSajdas } from "#lib/search/nav/match.js";

import { SAJDA_ALIASES } from "#lib/search/palette/aliases.js";
import { PaletteGroups } from "#lib/search/palette/groups.js";
import { hasKeyword } from "#lib/search/palette/query.js";
import { ayahHref, openVerse } from "#lib/search/palette/quran-nav.js";
import type { PaletteEntry, PaletteQuery, PaletteSource } from "#lib/search/palette/types.js";

const SOURCE_ID = "quran.sajdas";

function sajdaDetail(sajdaKind: "recommended" | "obligatory"): string {
  if (sajdaKind === "obligatory") return "Obligatory prostration";
  return "Recommended prostration";
}

export const quranSajdasSource: PaletteSource = {
  id: SOURCE_ID,
  groups: [PaletteGroups.Sajdas],
  limit: 15,

  enabled(query) {
    return hasKeyword(query.parsed, SAJDA_ALIASES);
  },

  entries(query: PaletteQuery): PaletteEntry[] {
    const matches = matchSajdas(query.quranData, query.parsed);
    const entries: PaletteEntry[] = [];
    for (const match of matches) {
      if (match.target.kind !== "sajda") continue;
      const surah = query.quranData.surahByNum(match.target.surah);
      const href = ayahHref(query.routeContext, query.quranData, match.target.surah, match.target.ayah);
      if (!surah || !href) continue;
      entries.push({
        id: `${SOURCE_ID}:${match.target.surah}:${match.target.ayah}`,
        sourceId: SOURCE_ID,
        groupId: PaletteGroups.Sajdas.id,
        label: `${surah.name} ${match.target.surah}:${match.target.ayah}`,
        detail: sajdaDetail(match.target.sajdaKind),
        arabic: surah.arabic,
        icon: "bookmark",
        score: match.score,
        href,
        run: openVerse(match.target.surah),
        dedupeKey: `sajda:${match.target.surah}:${match.target.ayah}`,
      });
    }
    return entries;
  },
};
