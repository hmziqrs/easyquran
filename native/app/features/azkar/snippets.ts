import { EqSync } from "eq-native";

import { I18nStore } from "../../stores/app";
import { asRecord, numberOf, records, stringOf, type JsonRecord } from "../browse/data";

export type SnippetKind = "essential" | "azkar" | "dua";

export interface SnippetRef {
  surah: number;
  ayahStart: number;
  ayahEnd: number;
}

export interface Snippet {
  slug: string;
  kind: SnippetKind;
  title: string;
  description: string;
  refs: readonly SnippetRef[];
}

const KINDS: readonly SnippetKind[] = ["essential", "azkar", "dua"];

const KIND_COPY: Record<SnippetKind, { key: string; fallback: string }> = {
  essential: { key: "native_azkar_kind_essential", fallback: "Essentials" },
  azkar: { key: "native_azkar_kind_azkar", fallback: "Azkar" },
  dua: { key: "native_azkar_kind_dua", fallback: "Duas" },
};

export function snippetKindCopy(kind: SnippetKind): { key: string; fallback: string } {
  return KIND_COPY[kind];
}

function localized(value: unknown): string {
  const text = asRecord(value);
  if (text === null) return "";
  const en = stringOf(text, "en") ?? "";
  if (I18nStore.locale() !== "ar") return en;
  return stringOf(text, "ar") ?? en;
}

function kindOf(row: JsonRecord): SnippetKind {
  const raw = stringOf(row, "kind");
  return KINDS.find((kind) => kind === raw) ?? "azkar";
}

function decodeRefs(value: unknown): SnippetRef[] {
  const out: SnippetRef[] = [];
  for (const row of records(value)) {
    const surah = numberOf(row, "surah");
    const ayahStart = numberOf(row, "ayahStart");
    const ayahEnd = numberOf(row, "ayahEnd");
    if (surah === null || ayahStart === null || ayahEnd === null) continue;
    out.push({ surah, ayahStart, ayahEnd });
  }
  return out;
}

function decodeSnippet(value: unknown): Snippet | null {
  const row = asRecord(value);
  if (row === null) return null;
  const slug = stringOf(row, "slug");
  if (slug === null) return null;
  return {
    slug,
    kind: kindOf(row),
    title: localized(row["title"]),
    description: localized(row["description"]),
    refs: decodeRefs(row["refs"]),
  };
}

export function snippetList(): Snippet[] {
  const out: Snippet[] = [];
  for (const row of records(EqSync.azkar())) {
    const snippet = decodeSnippet(row);
    if (snippet !== null) out.push(snippet);
  }
  return out;
}

export function snippetFor(slug: string): Snippet | null {
  return decodeSnippet(EqSync.azkarItem(slug));
}
