import type { AboutCounts } from "#lib/i18n/about-copy.js";
import { TRANSLATION_CATALOGUE } from "#lib/quran/catalogue.js";

export function aboutCounts(): AboutCounts {
  return {
    translations: TRANSLATION_CATALOGUE.length,
    languages: new Set(TRANSLATION_CATALOGUE.map((t) => t.language)).size,
  };
}
