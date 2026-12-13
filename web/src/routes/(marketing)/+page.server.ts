import { createQuranData } from "#lib/data/quran-data.js";

import quranDataRaw from "../../../static/quran-meta/quran-data.json";

export interface OftenOpenedSurah {
  num: number;
  slug: string;
  name: string;
  arabic: string;
}

const OFTEN_OPENED = [1, 18, 36, 55, 67] as const;

export const load = () => {
  const data = createQuranData(quranDataRaw);
  const byNum = new Map(data.surahs.map((s) => [s.num, s]));
  const oftenOpened: OftenOpenedSurah[] = [];
  for (const num of OFTEN_OPENED) {
    const s = byNum.get(num);
    if (s) {
      oftenOpened.push({ num: s.num, slug: s.slug, name: s.name, arabic: s.arabic });
    }
  }
  return { oftenOpened };
};
