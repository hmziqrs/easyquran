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

export function wordKey(coordinate: WordCoordinate): WordKey {
  return `${coordinate.surah}:${coordinate.ayah}:${coordinate.word}`;
}
