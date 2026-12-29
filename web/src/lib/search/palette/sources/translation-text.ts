import type { TranslationCatalogueEntry } from "#lib/data/quran-types.js";
import { surahRouteContext, translationIdFromSegments } from "#lib/data/quran.js";
import { peekTranslationName, TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
import { containsArabicScript } from "#lib/quran/search/normalize-latin.js";
import { MIN_QUERY_LEN } from "#lib/quran/search/normalize.js";
import type { AyahCoordinateValidator } from "#lib/quran/wire.js";
import { quranWorker } from "#lib/quran/worker-client.js";
import { reader } from "#lib/stores/reader.svelte.js";
import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";

import { ALL_KEYWORD_ALIASES } from "#lib/search/palette/aliases.js";
import { PaletteGroups } from "#lib/search/palette/groups.js";
import { residualText } from "#lib/search/palette/query.js";
import { ayahHref, openVerse } from "#lib/search/palette/quran-nav.js";
import type { PaletteEntry, PaletteQuery, PaletteSource } from "#lib/search/palette/types.js";

const SOURCE_ID = "translation.text";
const LIMIT = 8;

function scopeFor(query: PaletteQuery): TranslationCatalogueEntry | null {
  const ctx = query.routeContext;
  if (ctx.kind === "translation") {
    return TRANSLATION_CATALOGUE_BY_ID.get(translationIdFromSegments(ctx.lang, ctx.translator)) ?? null;
  }
  const lastReadSource = reader.lastRead?.sourceId;
  if (lastReadSource) {
    const entry = TRANSLATION_CATALOGUE_BY_ID.get(lastReadSource);
    if (entry) return entry;
  }
  const pinned = stackedTranslations.ids[0];
  return pinned ? (TRANSLATION_CATALOGUE_BY_ID.get(pinned) ?? null) : null;
}

function searchableText(query: PaletteQuery): string {
  return residualText(query.parsed, ALL_KEYWORD_ALIASES);
}

export const translationTextSource: PaletteSource = {
  id: SOURCE_ID,
  groups: [PaletteGroups.TranslationText],
  limit: LIMIT,

  enabled: (query) => {
    const text = searchableText(query);
    if (text.length < MIN_QUERY_LEN) return false;
    if (containsArabicScript(text)) return false;
    return scopeFor(query)?.direction === "ltr";
  },

  async search(query, signal) {
    const scope = scopeFor(query);
    if (!scope || scope.direction !== "ltr") return [];
    const text = searchableText(query);
    if (text.length < MIN_QUERY_LEN || containsArabicScript(text)) return [];

    const cached = await quranWorker.hasTranslation(scope.id);
    if (signal.aborted) return [];
    if (!cached) {
      void quranWorker.ensureTranslation(scope.id).catch(() => {});
      return [];
    }

    const validateCoordinate: AyahCoordinateValidator = (globalIndex, surah, ayah) =>
      query.quranData.globalIndexOf(surah, ayah) === globalIndex;
    const response = await quranWorker.searchTranslation(scope.id, text, { limit: query.limit }, validateCoordinate);
    if (signal.aborted) return [];

    const detail = peekTranslationName(scope.id) ?? undefined;
    const entries: PaletteEntry[] = [];
    for (const hit of response.results) {
      const num = hit.ayah.surah;
      const ayah = hit.ayah.ayah;
      const surah = query.quranData.surahByNum(num);
      if (!surah) continue;
      const href = ayahHref(surahRouteContext(scope.id), query.quranData, num, ayah);
      if (!href) continue;
      entries.push({
        id: `${SOURCE_ID}:tayah:${scope.id}:${num}:${ayah}`,
        sourceId: SOURCE_ID,
        groupId: PaletteGroups.TranslationText.id,
        label: `${surah.name} ${num}:${ayah}`,
        detail,
        preview: hit.ayah.text ? { text: hit.ayah.text, highlights: hit.highlights, dir: scope.direction } : undefined,
        icon: "search",
        score: 0.7,
        href,
        run: openVerse(num),
        dedupeKey: `tayah:${scope.id}:${num}:${ayah}`,
      });
    }
    return entries;
  },
};
