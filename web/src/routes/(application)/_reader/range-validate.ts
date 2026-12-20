import type { QuranData } from "#lib/data/quran-data.js";

export function ayahIndexValidator(
  quranData: QuranData,
): (globalIndex: number, surah: number, ayah: number) => boolean {
  return (globalIndex, surah, ayah) => quranData.globalIndexOf(surah, ayah) === globalIndex;
}
