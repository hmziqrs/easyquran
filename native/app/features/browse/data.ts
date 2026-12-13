import { EqQuran, EqRoutes, type DivisionKind } from "eq-native";

import { openRoute } from "../../shell/router";

export type JsonRecord = Readonly<Record<string, unknown>>;

export function asRecord(value: unknown): JsonRecord | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  return value as JsonRecord;
}

export function asList(value: unknown): readonly unknown[] {
  if (!Array.isArray(value)) return [];
  return value;
}

export function numberOf(source: JsonRecord, key: string): number | null {
  const value = source[key];
  if (typeof value !== "number" || !Number.isFinite(value)) return null;
  return value;
}

export function stringOf(source: JsonRecord, key: string): string | null {
  const value = source[key];
  if (typeof value !== "string") return null;
  return value;
}

export function records(value: unknown): JsonRecord[] {
  const out: JsonRecord[] = [];
  for (const entry of asList(value)) {
    const record = asRecord(entry);
    if (record !== null) out.push(record);
  }
  return out;
}

export interface SurahInfo {
  num: number;
  slug: string;
  name: string;
  arabic: string;
  transliteration: string;
  meaning: string;
  place: string;
  ayahCount: number;
}

export interface VerseRef {
  surah: number;
  ayah: number;
}

export interface DivisionInfo {
  index: number;
  first: VerseRef;
  last: VerseRef;
}

function decodeSurah(row: JsonRecord): SurahInfo | null {
  const num = numberOf(row, "num");
  if (num === null) return null;
  return {
    num,
    slug: stringOf(row, "slug") ?? "",
    name: stringOf(row, "name") ?? "",
    arabic: stringOf(row, "arabic") ?? "",
    transliteration: stringOf(row, "transliteration") ?? "",
    meaning: stringOf(row, "meaning") ?? "",
    place: stringOf(row, "place") ?? "",
    ayahCount: numberOf(row, "ayahCount") ?? 0,
  };
}

let surahCache: readonly SurahInfo[] | null = null;

export function surahList(): readonly SurahInfo[] {
  if (surahCache !== null) return surahCache;
  const out: SurahInfo[] = [];
  for (const row of records(EqQuran.surahs(false))) {
    const surah = decodeSurah(row);
    if (surah !== null) out.push(surah);
  }
  surahCache = out;
  return out;
}

export function surahInfo(num: number): SurahInfo | undefined {
  return surahList()[num - 1];
}

export function surahName(num: number): string {
  return surahInfo(num)?.name ?? String(num);
}

export function verseLabel(surah: number, ayah: number): string {
  return `${surahName(surah)} ${surah}:${ayah}`;
}

function decodeRef(value: unknown): VerseRef | null {
  const row = asRecord(value);
  if (row === null) return null;
  const surah = numberOf(row, "surah");
  const ayah = numberOf(row, "ayah");
  if (surah === null || ayah === null) return null;
  return { surah, ayah };
}

const divisionCache = new Map<DivisionKind, readonly DivisionInfo[]>();

export function divisionList(kind: DivisionKind): readonly DivisionInfo[] {
  const cached = divisionCache.get(kind);
  if (cached !== undefined) return cached;
  const out: DivisionInfo[] = [];
  for (const row of records(EqQuran.divisions(kind))) {
    const index = numberOf(row, "index");
    const first = decodeRef(row["first"]);
    const last = decodeRef(row["last"]);
    if (index === null || first === null || last === null) continue;
    out.push({ index, first, last });
  }
  divisionCache.set(kind, out);
  return out;
}

export function globalIndex(surah: number, ayah: number): number | null {
  const row = asRecord(EqQuran.position(surah, ayah));
  if (row === null) return null;
  return numberOf(row, "global");
}

export interface AyahText {
  surah: number;
  ayah: number;
  text: string;
}

export function decodeAyahs(value: unknown): AyahText[] {
  const out: AyahText[] = [];
  for (const row of records(value)) {
    const surah = numberOf(row, "surah");
    const ayah = numberOf(row, "ayah");
    const text = stringOf(row, "text");
    if (surah === null || ayah === null || text === null) continue;
    out.push({ surah, ayah, text });
  }
  return out;
}

export function decodeAyah(value: unknown): AyahText | null {
  return decodeAyahs([value])[0] ?? null;
}

export function openPath(path: string | null | undefined): void {
  if (path === null || path === undefined) return;
  openRoute(path);
}

export function ayahPath(surah: number, ayah: number, sourceId?: string | null): string | null {
  return EqRoutes.surahAyahPath(surah, ayah, sourceId ?? null);
}

export function errorText(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}
