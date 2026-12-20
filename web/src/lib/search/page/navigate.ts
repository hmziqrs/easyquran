import type { QuranData } from "#lib/data/quran-data.js";
import {
  globalPagePathFor,
  juzPathFor,
  surahAyahPathFor,
  surahPathFor,
  surahRouteContext,
  type SurahRouteContext,
} from "#lib/data/quran.js";
import { markEntry } from "#lib/sessions/entry.js";
import { reader } from "#lib/stores/reader.svelte.js";

function contextFor(sectionId: string): SurahRouteContext {
  if (sectionId === "arabic") return { kind: "arabic" };
  return surahRouteContext(sectionId);
}

export function ayahHrefFor(sectionId: string, quranData: QuranData, surah: number, ayah: number): string | null {
  const entry = quranData.surahByNum(surah);
  if (!entry) return null;
  if (!quranData.surahLocalPageForAyah(surah, ayah)) return null;
  return surahAyahPathFor(contextFor(sectionId), entry, ayah);
}

export function surahHrefFor(sectionId: string, quranData: QuranData, surah: number): string | null {
  const entry = quranData.surahByNum(surah);
  return entry ? surahPathFor(contextFor(sectionId), entry) : null;
}

export function juzHrefFor(sectionId: string, n: number): string {
  return juzPathFor(contextFor(sectionId), n);
}

export function pageHrefFor(sectionId: string, n: number): string {
  return globalPagePathFor(contextFor(sectionId), n);
}

export const openVerse =
  (surah: number): (() => void) =>
  () => {
    markEntry({ origin: "search", exact: true });
    reader.openVerse(surah);
  };
