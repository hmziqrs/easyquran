import type { QuranData } from "#lib/data/quran-data.js";

export interface OftenOpenedSurah {
  num: number;
  slug: string;
  name: string;
  arabic: string;
}

const OFTEN_OPENED = [1, 18, 36, 55, 67] as const;

export function oftenOpenedRows(quran: QuranData): OftenOpenedSurah[] {
  return OFTEN_OPENED.flatMap((num) => {
    const s = quran.surahByNum(num);
    return s ? [{ num: s.num, slug: s.slug, name: s.name, arabic: s.arabic }] : [];
  });
}
