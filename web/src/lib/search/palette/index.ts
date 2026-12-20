import { registerPaletteSource } from "./registry";
import { appActionsSource } from "./sources/app-actions";
import { quranRangesSource } from "./sources/quran-ranges";
import { quranReferenceSource } from "./sources/quran-reference";
import { quranSajdasSource } from "./sources/quran-sajdas";
import { quranSurahsSource } from "./sources/quran-surahs";
import { quranTextSource } from "./sources/quran-text";
import { searchRecentsSource } from "./sources/search-recents";
import { searchRoutesSource } from "./sources/search-routes";
import { settingsRoutesSource } from "./sources/settings-routes";
import { siteRoutesSource } from "./sources/site-routes";
import { translationTextSource } from "./sources/translation-text";

export const BUILTIN_PALETTE_SOURCES = [
  quranReferenceSource,
  quranSurahsSource,
  searchRecentsSource,
  quranTextSource,
  translationTextSource,
  quranRangesSource,
  quranSajdasSource,
  settingsRoutesSource,
  searchRoutesSource,
  siteRoutesSource,
  appActionsSource,
] as const;

let registered = false;

export function registerBuiltinPaletteSources(): void {
  if (registered) return;
  registered = true;
  for (const source of BUILTIN_PALETTE_SOURCES) registerPaletteSource(source);
}

export { PaletteGroups } from "./groups";
export { createPaletteEngine, SEARCH_DEBOUNCE_MS, type PaletteEngine } from "./engine.svelte";
export {
  DEFAULT_SOURCE_LIMIT,
  collectAsyncEntries,
  collectSyncEntries,
  dedupeEntries,
  paletteGroups,
  paletteSources,
  registerPaletteSource,
  sectionsFor,
  unregisterPaletteSource,
  type PaletteSection,
} from "./registry";
export { parseQuery, residualText } from "./query";
export { resolveHref } from "./href";
export type { PaletteEntry, PaletteGroup, PaletteQuery, PaletteSource, ParsedQuery } from "./types";
