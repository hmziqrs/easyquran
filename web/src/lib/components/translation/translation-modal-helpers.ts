import type { TranslationCatalogueEntry } from "#lib/data/quran-types.js";
import { flagFor, nativeNameFor, type TranslationProvenance } from "#lib/quran/catalogue.js";

export type LanguageGroup = {
  language: string;
  code: string;
  flag: string;
  autonym: string | null;
  entries: TranslationCatalogueEntry[];
};

export type AuthorGroup = {
  key: string;
  representative: TranslationCatalogueEntry;
  rest: readonly TranslationCatalogueEntry[];
};

export type TranslationListKind = "rail" | "recent" | "search" | "tafsir" | "variant";

export const SOURCE_SHORT = {
  qul: "QUL",
  quranenc: "QuranEnc",
  tanzil: "Tanzil",
} satisfies Record<TranslationProvenance, string>;

export const PROVENANCE_DOT = {
  qul: "bg-primary",
  quranenc: "bg-warning",
  tanzil: "bg-success",
} satisfies Record<TranslationProvenance, string>;

const ARABIC_SCRIPT_CODES = new Set(["ar", "fa", "ku", "ps", "sd", "ug", "ur"]);

export const languageCollator = new Intl.Collator("en", { sensitivity: "base" });

export function scriptFontClass(languageCode: string): string {
  void languageCode;
  return "";
}

export function isArabicScriptLanguage(languageCode: string): boolean {
  return ARABIC_SCRIPT_CODES.has(languageCode);
}

export function buildLanguageGroups(rows: readonly TranslationCatalogueEntry[]): LanguageGroup[] {
  const map = new Map<string, TranslationCatalogueEntry[]>();
  for (const entry of rows) {
    const bucket = map.get(entry.languageCode);
    if (bucket) bucket.push(entry);
    else map.set(entry.languageCode, [entry]);
  }
  return [...map.entries()]
    .map(([code, entries]) => ({
      language: entries[0]?.language ?? "",
      code,
      flag: flagFor(code).flag,
      autonym: nativeNameFor(code),
      entries: [...entries].sort((a, b) => languageCollator.compare(a.name, b.name)),
    }))
    .sort((a, b) => languageCollator.compare(a.language, b.language));
}

export function compareRailGroups(a: LanguageGroup, b: LanguageGroup, priorityCodes: readonly string[]): number {
  const indexA = priorityCodes.indexOf(a.code);
  const indexB = priorityCodes.indexOf(b.code);
  const rankA = indexA !== -1 ? indexA : Number.MAX_SAFE_INTEGER;
  const rankB = indexB !== -1 ? indexB : Number.MAX_SAFE_INTEGER;
  if (rankA !== rankB) return rankA - rankB;
  return languageCollator.compare(a.language, b.language);
}

export function rowLabel(entry: TranslationCatalogueEntry): string {
  return entry.translator ?? entry.name;
}

export function hasAuthorLine(entry: TranslationCatalogueEntry): boolean {
  if (entry.translator === null) return false;
  return entry.translator.trim().toLowerCase() !== entry.name.trim().toLowerCase();
}

export function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}
