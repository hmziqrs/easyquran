import { readFileSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";

import { TRANSLATIONS } from "../../web/src/lib/data/translations.ts";

export const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const QURAN_ROOT = path.join(REPO_ROOT, "db", "quran");
export const FOOTNOTES_ROOT = path.join(QURAN_ROOT, "footnotes");
export const QUL_NOTES_MIRROR = path.join(FOOTNOTES_ROOT, "mirror", "qul-notes.jsonl");

export interface Verse {
  readonly sura: number;
  readonly aya: number;
  readonly text: string;
}

export interface QulSource {
  readonly id: string;
  readonly verses: readonly Verse[];
}

function readRows<T>(file: string, sql: string): T[] {
  const db = new DatabaseSync(file, { readOnly: true });
  try {
    return db.prepare(sql).all() as T[];
  } finally {
    db.close();
  }
}

function translationVerses(filePath: string): Verse[] {
  return readRows<Verse>(
    path.join(QURAN_ROOT, "translations", filePath),
    'select sura, aya, text from quran_text order by "index"',
  );
}

export function qulSources(): QulSource[] {
  return TRANSLATIONS.flatMap((translation) => {
    if (!translation.id.startsWith("qul.")) return [];
    const verses = translationVerses(translation.filePath);
    if (!verses.some((verse) => verse.text.includes("foot_note"))) return [];
    return [{ id: translation.id, verses }];
  });
}

export interface QuranEncRow {
  readonly sura: number;
  readonly aya: number;
  readonly translation: string;
  readonly footnotes: string;
}

export function quranEncSources(): { id: string; rows: QuranEncRow[] }[] {
  const root = path.join(QURAN_ROOT, "quranenc");
  const index = JSON.parse(readFileSync(path.join(root, "index.json"), "utf8")) as {
    translations: { id: string; file: { mirror: string } }[];
  };
  const mirrors = new Map(index.translations.map((entry) => [entry.id, entry.file.mirror]));
  return TRANSLATIONS.flatMap((translation) => {
    if (!translation.id.startsWith("quranenc.")) return [];
    const mirror = mirrors.get(translation.id);
    if (!mirror) throw new Error(`${translation.id}: missing from the QuranEnc index`);
    const rows = readRows<QuranEncRow>(
      path.join(root, mirror),
      "select sura, aya, translation, coalesce(footnotes, '') as footnotes from translations order by sura, aya",
    );
    return [{ id: translation.id, rows }];
  });
}
