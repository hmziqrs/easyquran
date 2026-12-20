import { QuranDataEnvironment } from "#lib/quran/environment.js";

export type ArabicFontId =
  | "amiri"
  | "scheherazade-new"
  | "noto-naskh-arabic"
  | "kfgqpc-hafs"
  | "kfgqpc-taha-v1"
  | "kfgqpc-taha-v1-bold"
  | "digitalkhatt-indopak";
export type TranslationFamily = "sans" | "serif";

export interface ArabicFontDef {
  readonly id: ArabicFontId;
  readonly family: string;
  readonly stack: string;
  readonly file?: () => Promise<string>;
  readonly format?: "woff2" | "truetype";
  readonly productionEnabled: boolean;
}

export interface TranslationFamilyDef {
  readonly id: TranslationFamily;
  readonly stack: string;
}

export const ARABIC_FONT_IDS: readonly ArabicFontId[] = [
  "amiri",
  "scheherazade-new",
  "noto-naskh-arabic",
  "kfgqpc-hafs",
  "kfgqpc-taha-v1",
  "kfgqpc-taha-v1-bold",
  "digitalkhatt-indopak",
];

export const DEFAULT_ARABIC_FONT: ArabicFontId = "kfgqpc-hafs";
export const DEFAULT_TRANSLATION_FAMILY: TranslationFamily = "sans";

const ARABIC_FALLBACKS = `"Traditional Arabic", "Geeza Pro", serif`;

export const ARABIC_FONTS: readonly ArabicFontDef[] = [
  {
    id: "amiri",
    family: "Amiri",
    stack: `"Amiri", "Scheherazade New", ${ARABIC_FALLBACKS}`,
    productionEnabled: true,
  },
  {
    id: "scheherazade-new",
    family: "Scheherazade New",
    stack: `"Scheherazade New", "Amiri", ${ARABIC_FALLBACKS}`,
    file: () =>
      import("@fontsource/scheherazade-new/files/scheherazade-new-arabic-400-normal.woff2?url").then((m) => m.default),
    productionEnabled: true,
  },
  {
    id: "noto-naskh-arabic",
    family: "Noto Naskh Arabic",
    stack: `"Noto Naskh Arabic", "Amiri", ${ARABIC_FALLBACKS}`,
    file: () =>
      import("@fontsource/noto-naskh-arabic/files/noto-naskh-arabic-arabic-400-normal.woff2?url").then(
        (m) => m.default,
      ),
    productionEnabled: true,
  },
  {
    id: "kfgqpc-hafs",
    family: "KFGQPC Uthmanic Hafs",
    stack: `"KFGQPC Uthmanic Hafs", "Amiri", ${ARABIC_FALLBACKS}`,
    file: () => Promise.resolve("/fonts/uthmanic-hafs-v22.ttf"),
    format: "truetype",
    productionEnabled: true,
  },
  {
    id: "kfgqpc-taha-v1",
    family: "KFGQPC Uthman Taha Naskh v1",
    stack: `"KFGQPC Uthman Taha Naskh v1", "Amiri", ${ARABIC_FALLBACKS}`,
    file: () => Promise.resolve("/fonts/uthman-taha-naskh-v1.woff2"),
    productionEnabled: true,
  },
  {
    id: "kfgqpc-taha-v1-bold",
    family: "KFGQPC Uthman Taha Naskh v1 Bold",
    stack: `"KFGQPC Uthman Taha Naskh v1 Bold", "Amiri", ${ARABIC_FALLBACKS}`,
    file: () => Promise.resolve("/fonts/uthman-taha-naskh-v1-bold.woff2"),
    productionEnabled: true,
  },
  {
    id: "digitalkhatt-indopak",
    family: "DigitalKhatt IndoPak",
    stack: `"DigitalKhatt IndoPak", "Noto Nastaliq Urdu", "Amiri", ${ARABIC_FALLBACKS}`,
    file: () => Promise.resolve("/fonts/digitalkhatt-indopak.woff2"),
    productionEnabled: true,
  },
];

export const TRANSLATION_FAMILIES: readonly TranslationFamilyDef[] = [
  { id: "sans", stack: "var(--font-sans)" },
  { id: "serif", stack: `ui-serif, Georgia, "Times New Roman", serif` },
];

export function arabicFontDef(id: ArabicFontId): ArabicFontDef {
  return ARABIC_FONTS.find((f) => f.id === id) ?? (ARABIC_FONTS[0] as ArabicFontDef);
}

export function arabicFontStack(id: ArabicFontId): string {
  return arabicFontDef(id).stack;
}

export function enabledArabicFontIds(environment: QuranDataEnvironment): readonly ArabicFontId[] {
  if (environment !== QuranDataEnvironment.Production) return ARABIC_FONT_IDS;
  return ARABIC_FONTS.filter((font) => font.productionEnabled).map((font) => font.id);
}

export function translationFamilyStack(id: TranslationFamily): string {
  const def = TRANSLATION_FAMILIES.find((f) => f.id === id);
  return def?.stack ?? "var(--font-sans)";
}
