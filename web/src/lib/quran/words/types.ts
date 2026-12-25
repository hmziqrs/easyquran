export type WordDirection = "ltr" | "rtl";

export interface WordCoordinate {
  readonly surah: number;
  readonly ayah: number;
  readonly word: number;
}

export type WordKey = `${number}:${number}:${number}`;

export interface WordEntry {
  readonly meaning: string;
  readonly transliteration: string;
  readonly arabic?: string;
}

export interface WordSource {
  readonly id: string;
  readonly meaningLanguage: string;
  readonly meaningDirection: WordDirection;
  readonly licence: string;
  readonly attribution: string;
  readonly delivery: "bundled";
  readonly load: (surah: number) => Promise<ReadonlyMap<WordKey, WordEntry>>;
  readonly resolveWord?: (arabicWord: string) => WordEntry | undefined;
}

export interface MeaningSource {
  readonly id: string;
  readonly name: string;
  readonly meaningLanguage: string;
  readonly meaningDirection: WordDirection;
  readonly licence: string;
  readonly attribution: string;
  readonly productionEnabled: boolean;
}

export function wordKey(coordinate: WordCoordinate): WordKey {
  return `${coordinate.surah}:${coordinate.ayah}:${coordinate.word}`;
}
