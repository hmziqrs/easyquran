import { transliterate } from "./transliterate.ts";
import type { WordEntry, WordKey, WordSource } from "./types.ts";

const NO_TABLE: ReadonlyMap<WordKey, WordEntry> = new Map();

function resolveTransliteration(arabicWord: string): WordEntry | undefined {
  const transliteration = transliterate(arabicWord);
  if (transliteration === "") return undefined;
  return { meaning: "", transliteration };
}

export const TRANSLITERATION_SOURCE: WordSource = Object.freeze({
  id: "eq.translit.en",
  meaningLanguage: "en",
  meaningDirection: "ltr",
  licence: "CC0-1.0",
  attribution: "EasyQuran deterministic Arabic transliteration",
  delivery: "bundled",
  load: () => Promise.resolve(NO_TABLE),
  resolveWord: resolveTransliteration,
});

export const WORD_SOURCES: readonly WordSource[] = Object.freeze([TRANSLITERATION_SOURCE]);

export function validateWordSources(sources: readonly WordSource[]): void {
  const seen = new Set<string>();
  for (const source of sources) {
    if (source.id.trim() === "") throw new Error("[words] source with empty id");
    if (seen.has(source.id)) throw new Error(`[words] duplicate source id: ${source.id}`);
    seen.add(source.id);
    if (source.licence.trim() === "") throw new Error(`[words] ${source.id}: no licence`);
    if (source.attribution.trim() === "") throw new Error(`[words] ${source.id}: no attribution`);
    if (source.meaningLanguage.trim() === "") throw new Error(`[words] ${source.id}: no language`);
  }
}
