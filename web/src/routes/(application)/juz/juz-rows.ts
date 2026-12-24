import { RangeKind, type QuranData } from "#lib/data/quran-data.js";

export interface JuzHizbRow {
  index: number;
  first: string;
}

export interface JuzBound {
  key: string;
  surahName: string;
}

export interface JuzSajdaRef {
  surah: number;
  ayah: number;
  kind: "obligatory" | "recommended";
}

export interface JuzIndexRow {
  index: number;
  first: JuzBound;
  last: JuzBound;
  sajdas: readonly JuzSajdaRef[];
  hizbs: readonly JuzHizbRow[];
}

export function juzRows(quran: QuranData): JuzIndexRow[] {
  const ajz = quran.ranges(RangeKind.Juz);
  const hizbQuarters = quran.ranges(RangeKind.HizbQuarter);

  function bound(key: string): JuzBound {
    const surah = quran.surahByNum(Number(key.split(":")[0]));
    return { key, surahName: surah?.name ?? "" };
  }

  function hizbsFor(juzIndex: number): JuzHizbRow[] {
    const out: JuzHizbRow[] = [];
    for (const half of [1, 2]) {
      const index = (juzIndex - 1) * 2 + half;
      const quarter = hizbQuarters[(index - 1) * 4];
      if (quarter) {
        out.push({ index, first: quarter.first });
      }
    }
    return out;
  }

  const sajdaByJuz = new Map<number, JuzSajdaRef[]>();
  for (const juz of ajz) {
    for (const sajda of quran.sajdas()) {
      if (sajda.globalIndex >= juz.startGlobal && sajda.globalIndex <= juz.endGlobal) {
        const refs = sajdaByJuz.get(juz.index) ?? [];
        refs.push({ surah: sajda.surah, ayah: sajda.ayah, kind: sajda.kind });
        sajdaByJuz.set(juz.index, refs);
      }
    }
  }

  return ajz.map((juz) => ({
    index: juz.index,
    first: bound(juz.first),
    last: bound(juz.last),
    sajdas: sajdaByJuz.get(juz.index) ?? [],
    hizbs: hizbsFor(juz.index),
  }));
}
