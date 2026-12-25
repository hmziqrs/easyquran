import { mkdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";

import { bracketMarkers, hasWords, plainText, qulMarkers, quranEncNotes } from "./footnotes-text.ts";
import { qulNoteIds, qulNotePages, qulPageText } from "./footnotes-mirrors.ts";
import {
  FOOTNOTES_ROOT,
  REPO_ROOT,
  quranEncSources,
  qulSources,
  type QulSource,
} from "./footnotes-sources.ts";

const OUTPUT = path.join(FOOTNOTES_ROOT, "footnotes-2026-12.sqlite");
const REPORT = path.join(FOOTNOTES_ROOT, "coverage.json");
const COUNTS = path.join(REPO_ROOT, "web", "src", "lib", "data", "footnotes.json");

interface Row {
  readonly id: string;
  readonly surah: number;
  readonly ayah: number;
  readonly marker: string;
  readonly text: string;
}

interface Coverage {
  markers: number;
  notes: number;
  notesWithoutMarker: number;
  versesWithLostFootnotes: number;
  readonly unmatched: string[];
}

function emptyCoverage(): Coverage {
  return {
    markers: 0,
    notes: 0,
    notesWithoutMarker: 0,
    versesWithLostFootnotes: 0,
    unmatched: [],
  };
}

function collectQul(source: QulSource, pages: Map<string, string>, rows: Row[]): Coverage {
  const coverage = emptyCoverage();
  for (const verse of source.verses) {
    for (const marker of new Set(qulMarkers(verse.text))) {
      coverage.markers += 1;
      const text = qulPageText(marker, pages.get(marker) ?? "");
      if (!text) {
        coverage.unmatched.push(`${verse.sura}:${verse.aya} [${marker}]`);
        continue;
      }
      coverage.notes += 1;
      rows.push({ id: source.id, surah: verse.sura, ayah: verse.aya, marker, text });
    }
  }
  return coverage;
}

function collectQuranEnc(
  source: ReturnType<typeof quranEncSources>[number],
  rows: Row[],
): Coverage {
  const coverage = emptyCoverage();
  for (const row of source.rows) {
    const markers = bracketMarkers(row.translation);
    const found = new Map<string, string>();
    for (const note of quranEncNotes(row.translation, row.footnotes)) {
      found.set(note.marker, note.text);
    }
    coverage.markers += markers.length;
    for (const marker of markers) {
      if (!found.has(marker)) coverage.unmatched.push(`${row.sura}:${row.aya} [${marker}]`);
    }
    if (hasWords(plainText(row.footnotes)) && found.size === 0) {
      coverage.versesWithLostFootnotes += 1;
    }
    for (const [marker, text] of found) {
      if (!markers.includes(marker)) coverage.notesWithoutMarker += 1;
      coverage.notes += 1;
      rows.push({ id: source.id, surah: row.sura, ayah: row.aya, marker, text });
    }
  }
  return coverage;
}

function compare(left: string, right: string): number {
  if (left === right) return 0;
  return left < right ? -1 : 1;
}

function writeDatabase(rows: readonly Row[]): void {
  const part = `${OUTPUT}.part`;
  rmSync(part, { force: true });
  const db = new DatabaseSync(part);
  db.exec("PRAGMA page_size = 4096");
  db.exec(
    "CREATE TABLE footnotes(translation_id TEXT, surah INTEGER, ayah INTEGER, marker TEXT, text TEXT, PRIMARY KEY(translation_id,surah,ayah,marker)) WITHOUT ROWID",
  );
  const insert = db.prepare("INSERT INTO footnotes VALUES (?, ?, ?, ?, ?)");
  db.exec("BEGIN");
  for (const row of rows) insert.run(row.id, row.surah, row.ayah, row.marker, row.text);
  db.exec("COMMIT");
  db.exec("VACUUM");
  db.close();
  renameSync(part, OUTPUT);
}

mkdirSync(FOOTNOTES_ROOT, { recursive: true });
const rows: Row[] = [];
const report: Record<string, Coverage> = {};
const pages = qulNotePages();
const qul = qulSources();
const uncached = qulNoteIds(qul).filter((id) => !pages.has(id));
if (uncached.length > 0) {
  throw new Error(`${uncached.length} QUL notes not mirrored yet; run mirror-footnotes.ts`);
}
for (const source of qul) report[source.id] = collectQul(source, pages, rows);
for (const source of quranEncSources()) {
  const coverage = collectQuranEnc(source, rows);
  if (coverage.markers > 0 || coverage.notes > 0 || coverage.versesWithLostFootnotes > 0) {
    report[source.id] = coverage;
  }
}

rows.sort(
  (left, right) =>
    compare(left.id, right.id) ||
    left.surah - right.surah ||
    left.ayah - right.ayah ||
    compare(left.marker, right.marker),
);
writeDatabase(rows);

const ids = Object.keys(report).sort(compare);
const counts = Object.fromEntries(
  ids.flatMap((id) => {
    const notes = report[id]?.notes ?? 0;
    return notes > 0 ? [[id, notes] as const] : [];
  }),
);
writeFileSync(COUNTS, `${JSON.stringify(counts, null, 2)}\n`);
writeFileSync(REPORT, `${JSON.stringify(report, null, 1)}\n`);

for (const id of ids) {
  const { markers, notes, notesWithoutMarker, unmatched, versesWithLostFootnotes } =
    report[id] as Coverage;
  process.stdout.write(
    `${id}: markers ${markers}, notes ${notes}, unmatched ${unmatched.length}, without marker ${notesWithoutMarker}, lost verses ${versesWithLostFootnotes}\n`,
  );
}
process.stdout.write(
  `${rows.length} notes, ${Object.keys(counts).length} translations, ${statSync(OUTPUT).size} bytes\n`,
);
