import { QURAN_DATA } from "#lib/server/quran-data.js";

export interface OftenOpenedSurah {
  num: number;
  slug: string;
  name: string;
  arabic: string;
}

const OFTEN_OPENED = [1, 18, 36, 55, 67] as const;

export const load = () => {
  const byNum = new Map(QURAN_DATA.surahs.map((s) => [s.num, s]));
  const oftenOpened: OftenOpenedSurah[] = [];
  for (const num of OFTEN_OPENED) {
    const s = byNum.get(num);
    if (s) {
      oftenOpened.push({ num: s.num, slug: s.slug, name: s.name, arabic: s.arabic });
    }
  }
  return { oftenOpened };
};
