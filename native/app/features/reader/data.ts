import { EqI18n, EqQuran } from "eq-native";
import { I18nStore, tr } from "../../stores/app";

export type Json = Record<string, unknown>;

export function asRecord(value: unknown): Json | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  return value as Json;
}

export function asList(value: unknown): unknown[] {
  if (Array.isArray(value)) return value;
  return [];
}

export function str(record: Json | null, key: string): string {
  const value = record?.[key];
  if (typeof value === "string") return value;
  return "";
}

export function optStr(record: Json | null, key: string): string | null {
  const value = record?.[key];
  if (typeof value === "string") return value;
  return null;
}

export function num(record: Json | null, key: string): number {
  const value = record?.[key];
  if (typeof value === "number") return value;
  return 0;
}

export function bool(record: Json | null, key: string): boolean {
  return record?.[key] === true;
}

export function trArgs(key: string, fallback: string, args: Record<string, string | number>): string {
  if (EqI18n.has(key)) return EqI18n.tArgs(I18nStore.locale(), key, args);
  let out = fallback;
  for (const [name, value] of Object.entries(args)) out = out.split(`{${name}}`).join(String(value));
  return out;
}

export function describeError(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

export interface SurahInfo {
  num: number;
  name: string;
  arabic: string;
  transliteration: string;
  meaning: string;
  place: string;
  ayahCount: number;
}

const surahCache = new Map<number, SurahInfo | null>();

export function surahInfo(n: number): SurahInfo | null {
  const cached = surahCache.get(n);
  if (cached !== undefined) return cached;
  const record = asRecord(EqQuran.surah(n));
  let info: SurahInfo | null = null;
  if (record !== null) {
    info = {
      num: num(record, "num"),
      name: str(record, "name"),
      arabic: str(record, "arabic"),
      transliteration: str(record, "transliteration"),
      meaning: str(record, "meaning"),
      place: str(record, "place"),
      ayahCount: num(record, "ayahCount"),
    };
  }
  surahCache.set(n, info);
  return info;
}

export interface CatalogueEntry {
  id: string;
  language: string;
  languageCode: string;
  direction: string;
  name: string;
  translator: string;
  sizeBytes: number;
  isTafsir: boolean;
  bundled: boolean;
  nativeName: string;
  flag: string;
  provenanceRank: number;
}

function entryOf(value: unknown): CatalogueEntry | null {
  const record = asRecord(value);
  if (record === null) return null;
  return {
    id: str(record, "id"),
    language: str(record, "language"),
    languageCode: str(record, "languageCode"),
    direction: str(record, "direction"),
    name: str(record, "name"),
    translator: str(record, "translator"),
    sizeBytes: num(record, "sizeBytes"),
    isTafsir: bool(record, "isTafsir"),
    bundled: bool(record, "bundled"),
    nativeName: str(record, "nativeName"),
    flag: str(record, "flag"),
    provenanceRank: num(record, "provenanceRank"),
  };
}

function entriesOf(value: unknown): CatalogueEntry[] {
  const out: CatalogueEntry[] = [];
  for (const item of asList(value)) {
    const entry = entryOf(item);
    if (entry !== null) out.push(entry);
  }
  return out;
}

let catalogueCache: CatalogueEntry[] | null = null;
let tafsirCache: CatalogueEntry[] | null = null;

export function catalogue(): CatalogueEntry[] {
  if (catalogueCache === null) catalogueCache = entriesOf(EqQuran.catalogue());
  return catalogueCache;
}

export function tafsirs(): CatalogueEntry[] {
  if (tafsirCache === null) tafsirCache = entriesOf(EqQuran.tafsirs());
  return tafsirCache;
}

export function catalogueEntry(id: string): CatalogueEntry | null {
  return catalogue().find((entry) => entry.id === id) ?? null;
}

export function translationLabel(id: string): string {
  const entry = catalogueEntry(id);
  if (entry !== null) return entry.name;
  return EqQuran.peekTranslationName(id) ?? id;
}

export function isArabicSource(id: string): boolean {
  return ARABIC_IDS.includes(id);
}

export const ARABIC_IDS: readonly string[] = ["uthmani", "uthmani-annotated", "simple-clean", "indopak", "tajweed"];
export const TAJWEED_SOURCE = "tajweed";

const SCRIPT_KEYS: Record<string, { key: string; fallback: string }> = {
  uthmani: { key: "settings_storage_script_uthmani", fallback: "Uthmani" },
  "uthmani-annotated": { key: "settings_storage_script_uthmani_annotated", fallback: "Uthmani (annotated)" },
  "simple-clean": { key: "settings_storage_script_simple_clean", fallback: "Simple clean" },
  indopak: { key: "settings_storage_script_indopak", fallback: "IndoPak" },
  tajweed: { key: "settings_storage_script_tajweed", fallback: "Tajweed" },
};

export function scriptLabel(id: string): string {
  const known = SCRIPT_KEYS[id];
  if (known === undefined) return id;
  return tr(known.key, known.fallback);
}

const BYTE_UNITS: readonly (readonly [number, string])[] = [
  [1024 ** 4, "TB"],
  [1024 ** 3, "GB"],
  [1024 ** 2, "MB"],
  [1024, "KB"],
];

export function formatBytes(n: number): string {
  if (n <= 0) return "—";
  for (const [size, unit] of BYTE_UNITS) {
    if (n >= size) return `${(n / size).toFixed(1)} ${unit}`;
  }
  return `${n} B`;
}
