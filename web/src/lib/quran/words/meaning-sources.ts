import type { MeaningSource, WordDirection, WordEntry, WordKey, WordSource } from "./types.ts";
import { wordKey } from "./types.ts";

export const WORD_DATA_PREFIX = "_words/";

export const ALIGNED_READER_SOURCES = ["uthmani-annotated", "uthmani"] as const;
export type AlignedReaderSource = (typeof ALIGNED_READER_SOURCES)[number];

export type WordRow = readonly [token: number, arabic: string, meaning: string];
export type WordSurahFile = Readonly<Record<string, readonly WordRow[]>>;

export function wordDataPath(id: string, readerSource: string, surah: number): string {
  return `${WORD_DATA_PREFIX}${id}/${readerSource}/${surah}.json`;
}

export function wordTable(surah: number, file: WordSurahFile): ReadonlyMap<WordKey, WordEntry> {
  const table = new Map<WordKey, WordEntry>();
  for (const [ayah, rows] of Object.entries(file)) {
    for (const [word, arabic, meaning] of rows) {
      table.set(wordKey({ surah, ayah: Number(ayah), word }), { meaning, arabic, transliteration: "" });
    }
  }
  return table;
}

export function meaningTableSource(source: MeaningSource, readerSource: AlignedReaderSource): WordSource {
  return {
    id: `${source.id}/${readerSource}`,
    meaningLanguage: source.meaningLanguage,
    meaningDirection: source.meaningDirection,
    licence: source.licence,
    attribution: source.attribution,
    delivery: "bundled",
    load: async (surah) => {
      const response = await fetch(`/${wordDataPath(source.id, readerSource, surah)}`);
      if (!response.ok) throw new Error(`[words] ${source.id}: HTTP ${response.status}`);
      return wordTable(surah, (await response.json()) as WordSurahFile);
    },
  };
}

function meaningSource(
  language: string,
  name: string,
  direction: WordDirection,
  productionEnabled: boolean,
): MeaningSource {
  return Object.freeze({
    id: `qurancom.wbw.${language}`,
    name,
    meaningLanguage: language,
    meaningDirection: direction,
    licence: "unverified",
    attribution: "Quran.com word-by-word",
    productionEnabled,
  });
}

export const WORD_MEANING_SOURCES: readonly MeaningSource[] = Object.freeze([
  meaningSource("en", "English", "ltr", false),
  meaningSource("ur", "اردو", "rtl", false),
  meaningSource("bn", "বাংলা", "ltr", false),
  meaningSource("hi", "हिन्दी", "ltr", false),
  meaningSource("id", "Indonesia", "ltr", false),
  meaningSource("fa", "فارسی", "rtl", false),
  meaningSource("ta", "தமிழ்", "ltr", false),
  meaningSource("tr", "Türkçe", "ltr", false),
]);

export function enabledMeaningSources(production: boolean): readonly MeaningSource[] {
  if (!production) return WORD_MEANING_SOURCES;
  return WORD_MEANING_SOURCES.filter((source) => source.productionEnabled);
}
