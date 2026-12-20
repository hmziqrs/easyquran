import { QURAN_DATA_URL } from "#lib/data/quran-data-client.js";
import { createQuranData, RangeKind } from "#lib/data/quran-data.js";

import type { PageLoad } from "./$types";

export const prerender = true;

export interface PageSurahRef {
  num: number;
  name: string;
  arabic: string;
}

export interface PageSajdaRef {
  surah: number;
  ayah: number;
}

export interface PageIndexRow {
  index: number;
  first: string;
  last: string;
  surahs: readonly PageSurahRef[];
  surahStarts: readonly number[];
  sajdas: readonly PageSajdaRef[];
  juz: number;
}

interface PageRange {
  index: number;
  first: string;
  last: string;
  startGlobal: number;
  endGlobal: number;
}

function collectPageSurahs(
  surahs: ReturnType<typeof createQuranData>["surahs"],
  startGlobal: number,
  endGlobal: number,
): { covered: PageSurahRef[]; starts: number[] } {
  const covered: PageSurahRef[] = [];
  const starts: number[] = [];
  for (const surah of surahs) {
    if (surah.startGlobal + surah.ayahCount - 1 < startGlobal) continue;
    if (surah.startGlobal > endGlobal) break;
    covered.push({ num: surah.num, name: surah.name, arabic: surah.arabic });
    if (surah.startGlobal >= startGlobal) starts.push(surah.num);
  }
  return { covered, starts };
}

function buildPageRows(quran: ReturnType<typeof createQuranData>): PageIndexRow[] {
  const pages: readonly PageRange[] = quran.ranges(RangeKind.Page);
  const ajz = quran.ranges(RangeKind.Juz);
  const surahs = quran.surahs;
  const sajdas = quran.sajdas();

  const rows: PageIndexRow[] = [];
  let sajdaCursor = 0;
  let juzCursor = 0;
  for (const page of pages) {
    while (juzCursor < ajz.length - 1) {
      const currentJuz = ajz[juzCursor];
      if (!currentJuz || currentJuz.endGlobal >= page.startGlobal) break;
      juzCursor += 1;
    }
    const { covered, starts } = collectPageSurahs(surahs, page.startGlobal, page.endGlobal);

    while (sajdaCursor < sajdas.length) {
      const s = sajdas[sajdaCursor];
      if (!s || s.globalIndex >= page.startGlobal) break;
      sajdaCursor += 1;
    }
    const pageSajdas: PageSajdaRef[] = [];
    for (let j = sajdaCursor; j < sajdas.length; j += 1) {
      const sajda = sajdas[j];
      if (!sajda || sajda.globalIndex > page.endGlobal) break;
      pageSajdas.push({ surah: sajda.surah, ayah: sajda.ayah });
    }

    rows.push({
      index: page.index,
      first: page.first,
      last: page.last,
      surahs: covered,
      surahStarts: starts,
      sajdas: pageSajdas,
      juz: ajz[juzCursor]?.index ?? 1,
    });
  }
  return rows;
}

export const load: PageLoad = async ({ fetch }) => {
  const response = await fetch(QURAN_DATA_URL, {
    headers: { accept: "application/json" },
  });
  if (!response.ok) {
    throw new Error(`[pages index] quran-data fetch failed: ${response.status}`);
  }
  const json = (await response.json()) as Parameters<typeof createQuranData>[0];
  return { rows: buildPageRows(createQuranData(json)) };
};
