/// <reference types="node" />

import { existsSync, readFileSync, rmSync, statSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";

import { alignVerse, type SourceWord } from "../../web/src/lib/quran/words/align.ts";
import {
  ALIGNED_READER_SOURCES,
  WORD_MEANING_SOURCES,
  type AlignedReaderSource,
  type WordRow,
} from "../../web/src/lib/quran/words/meaning-sources.ts";
import type { MeaningSource } from "../../web/src/lib/quran/words/types.ts";
import { detectEmbeddedPrefix, scalarSlice } from "../../web/src/lib/quran/view/source-view.ts";
import { rawPath } from "./mirror-words.ts";

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const OUT_ROOT = path.join(REPO_ROOT, "db", "quran", "words");
const READER_DB: Readonly<Record<AlignedReaderSource, string>> = {
  "uthmani-annotated": "quran-uthmani-annotated.sqlite",
  uthmani: "quran-uthmani.sqlite",
};
const TOTAL_VERSES = 6236;
const LANGUAGE_NAMES: Readonly<Record<string, string>> = {
  en: "english",
  ur: "urdu",
  bn: "bengali",
  hi: "hindi",
  id: "indonesian",
  fa: "persian",
  ta: "tamil",
  tr: "turkish",
};

interface Verse {
  readonly sura: number;
  readonly aya: number;
  readonly text: string;
}

interface ApiWord {
  readonly char_type_name: string;
  readonly text_uthmani: string;
  readonly translation?: { readonly text?: string | null; readonly language_name?: string };
}

interface ApiVerse {
  readonly verse_key: string;
  readonly words: readonly ApiWord[];
}

function log(message: string): void {
  process.stdout.write(`${message}\n`);
}

function readerVerses(source: AlignedReaderSource): readonly Verse[] {
  const database = new DatabaseSync(path.join(REPO_ROOT, "db", "quran", "arabic", READER_DB[source]), { readOnly: true });
  try {
    const rows = database.prepare("SELECT sura, aya, text FROM quran_text ORDER BY sura, aya").all() as unknown as Verse[];
    if (rows.length !== TOTAL_VERSES) throw new Error(`${source}: ${rows.length} verses`);
    if (source !== "uthmani") return rows;
    const opener = rows[0]?.text ?? "";
    return rows.map((row) => {
      if (row.aya !== 1 || row.sura === 1 || row.sura === 9) return row;
      const cut = detectEmbeddedPrefix(row.text, opener);
      if (cut === null) throw new Error(`${source}: no opener prefix at ${row.sura}:1`);
      return { ...row, text: scalarSlice(row.text, cut.bodyStartScalar) };
    });
  } finally {
    database.close();
  }
}

function sourceWords(language: string, fallbacks: string[]): ReadonlyMap<string, readonly SourceWord[]> {
  const expected = LANGUAGE_NAMES[language];
  const verses = new Map<string, readonly SourceWord[]>();
  for (let surah = 1; surah <= 114; surah += 1) {
    const payload = JSON.parse(readFileSync(rawPath(language, surah), "utf8")) as { verses: readonly ApiVerse[] };
    for (const verse of payload.verses) {
      const words = verse.words.filter((word) => word.char_type_name === "word");
      verses.set(
        verse.verse_key,
        words.map((word, index) => {
          const translated = word.translation?.language_name === expected;
          if (!translated) fallbacks.push(`${verse.verse_key}:${index + 1}`);
          return { arabic: word.text_uthmani, meaning: translated ? (word.translation?.text?.trim() ?? "") : "" };
        }),
      );
    }
  }
  return verses;
}

function unevenRows(rows: readonly WordRow[]): string {
  return rows
    .flatMap(([, arabic, meaning], index) =>
      meaning === "" ? [`${rows[index - 1]?.[1] ?? ""} + ${arabic} = "${rows[index - 1]?.[2] ?? ""}"`] : [],
    )
    .join(", ");
}

function build(
  source: MeaningSource,
  readers: ReadonlyMap<AlignedReaderSource, readonly Verse[]>,
  force: boolean,
): void {
  const out = path.join(OUT_ROOT, `${source.id}.sqlite`);
  if (existsSync(out) && !force) throw new Error(`refusing to overwrite ${out}; pass --force`);
  const fallbacks: string[] = [];
  const words = sourceWords(source.meaningLanguage, fallbacks);
  rmSync(out, { force: true });
  const database = new DatabaseSync(out);
  try {
    database.exec("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);");
    database.exec(
      "CREATE TABLE words (reader_source TEXT NOT NULL, sura INTEGER NOT NULL, aya INTEGER NOT NULL, token INTEGER NOT NULL, arabic TEXT NOT NULL, meaning TEXT NOT NULL, PRIMARY KEY (reader_source, sura, aya, token)) WITHOUT ROWID;",
    );
    const meta = database.prepare("INSERT INTO meta VALUES (?, ?)");
    meta.run("id", source.id);
    meta.run("language", source.meaningLanguage);
    meta.run("attribution", source.attribution);
    meta.run("licence", source.licence);
    meta.run("origin", "https://api.quran.com/api/v4/verses/by_chapter");
    const insert = database.prepare("INSERT INTO words VALUES (?, ?, ?, ?, ?, ?)");
    database.exec("BEGIN");
    for (const [reader, verses] of readers) {
      let split = 0;
      let merged = 0;
      let blank = 0;
      let total = 0;
      const unmatched: string[] = [];
      const uneven: string[] = [];
      for (const verse of verses) {
        const key = `${verse.sura}:${verse.aya}`;
        const alignment = alignVerse(verse.text, words.get(key) ?? []);
        split += alignment.split;
        merged += alignment.merged;
        if (alignment.unmatched.length > 0) unmatched.push(`${key} ${alignment.unmatched.join(" | ")}`);
        if (alignment.split + alignment.merged > 0) uneven.push(`${key} ${unevenRows(alignment.rows)}`);
        for (const [token, arabic, meaning] of alignment.rows) {
          total += 1;
          if (meaning === "") blank += 1;
          insert.run(reader, verse.sura, verse.aya, token, arabic, meaning);
        }
      }
      log(
        `${source.id} ${reader}: ${verses.length} verses, ${total} words, ${blank} without a meaning, ${split} split, ${merged} merged, ${unmatched.length} verses unmatched`,
      );
      for (const line of unmatched) log(`  unmatched ${line}`);
      if (source.meaningLanguage === "en") for (const line of uneven) log(`  uneven ${line}`);
    }
    database.exec("COMMIT");
  } finally {
    database.close();
  }
  log(`${source.id}: ${fallbacks.length} words the API did not give in this language, ${statSync(out).size} bytes`);
}

function main(): void {
  const force = process.argv.includes("--force");
  const readers = new Map(ALIGNED_READER_SOURCES.map((source) => [source, readerVerses(source)]));
  for (const source of WORD_MEANING_SOURCES) build(source, readers, force);
}

main();
