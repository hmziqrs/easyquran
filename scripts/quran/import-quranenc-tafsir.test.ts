import assert from "node:assert/strict";
import { mkdtempSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";

import {
  AYAS_PER_SURA,
  catalogueTuple,
  collectVerses,
  findTranslation,
  formatAttribution,
  formatMissingRanges,
  formatVersion,
  parseCliArgs,
  parseSuraPayload,
  parseTranslationList,
  type QuranEncVerse,
  sourceMetadata,
  writeTafsirSqlite,
} from "./import-quranenc-tafsir.ts";

const LIST_FIXTURE = {
  translations: [
    {
      key: "english_rwwad",
      direction: "ltr",
      language_iso_code: "en",
      version: "1.0.22",
      last_update: 1796818402,
      title: "English Translation - Rowwad Translation Center",
      description: null,
      file: "english_rwwad",
    },
    {
      key: "arabic_mokhtasar",
      direction: "rtl",
      language_iso_code: "ar",
      version: "1.0.3",
      last_update: 1704067200,
      title: "Al-Mukhtasar in Interpreting the Noble Quran",
      description: "Tafsir Center for Quranic Studies",
      file: "arabic_mokhtasar",
    },
  ],
};

const IDENTITY = {
  id: "ar.mukhtasar",
  language: "Arabic",
  name: "Al-Mukhtasar",
  translator: "Tafsir Center for Quranic Studies",
};

function fullSuras(): Map<number, QuranEncVerse[]> {
  const suras = new Map<number, QuranEncVerse[]>();
  AYAS_PER_SURA.forEach((count, i) => {
    const sura = i + 1;
    suras.set(sura, Array.from({ length: count }, (_, j) => ({ sura, aya: j + 1, text: " t" + sura + ":" + (j + 1) + " [1]" })));
  });
  return suras;
}

test("list payload parses QuranEnc string/number fields and finds a key", () => {
  const info = findTranslation(parseTranslationList(LIST_FIXTURE), "arabic_mokhtasar");
  assert.equal(info.direction, "rtl");
  assert.equal(info.languageCode, "ar");
  assert.equal(info.lastUpdate, 1704067200);
  assert.equal(findTranslation(parseTranslationList(LIST_FIXTURE), "english_rwwad").description, "");
  assert.throws(() => findTranslation(parseTranslationList(LIST_FIXTURE), "nope"), /no translation key nope/u);
  assert.throws(() => parseTranslationList({ result: [] }), /no translations array/u);
});

test("sura payload keeps text verbatim and rejects bad coordinates", () => {
  const verses = parseSuraPayload(
    { result: [{ id: "1", sura: "1", aya: "1", arabic_text: "x", translation: "  keep [1]  ", footnotes: "[1] n" }] },
    1,
  );
  assert.deepEqual(verses, [{ sura: 1, aya: 1, text: "  keep [1]  " }]);
  assert.throws(() => parseSuraPayload({ result: [{ sura: "2", aya: "1", translation: "" }] }, 1), /filed under sura 2/u);
  assert.throws(() => parseSuraPayload({ result: [{ sura: "1", aya: "8", translation: "" }] }, 1), /exceeds 7/u);
  assert.throws(
    () => parseSuraPayload({ result: [{ sura: "1", aya: "1", translation: "a" }, { sura: "1", aya: "1", translation: "b" }] }, 1),
    /duplicate aya 1/u,
  );
  assert.throws(() => parseSuraPayload({ result: [{ sura: "1", aya: "x", translation: "a" }] }, 1), /positive integer/u);
  assert.throws(() => parseSuraPayload("", 1), /no result array/u);
});

test("missing verses are detected, tiled as empty rows, and grouped into ranges", () => {
  const suras = fullSuras();
  suras.set(1, (suras.get(1) ?? []).filter((v) => v.aya !== 3 && v.aya !== 4));
  suras.set(2, (suras.get(2) ?? []).map((v) => (v.aya === 10 ? { ...v, text: "   " } : v)));
  suras.delete(114);
  const collected = collectVerses(suras);
  assert.equal(collected.rows.length, 6236);
  assert.equal(collected.present, 6236 - 2 - 1 - 6);
  assert.equal(formatMissingRanges(collected.missing), "1:3-4, 2:10, 114:1-6");
  assert.deepEqual(collected.rows[2], { index: 3, sura: 1, aya: 3, text: "" });
  assert.equal(collected.rows.at(-1)?.index, 6236);
  assert.equal(collected.rows[0]?.text, " t1:1 [1]");
});

test("attribution and version cite QuranEnc, the title, version and release date", () => {
  const info = findTranslation(parseTranslationList(LIST_FIXTURE), "arabic_mokhtasar");
  assert.equal(formatVersion(info), "v1.0.3 (2024-01-01)");
  assert.equal(
    formatAttribution(info),
    "Al-Mukhtasar in Interpreting the Noble Quran, v1.0.3 (2024-01-01). Source: QuranEnc.com (https://quranenc.com/translations/arabic_mokhtasar)",
  );
  const meta = new Map(sourceMetadata(info, IDENTITY));
  assert.equal(meta.get("source"), "QuranEnc.com");
  assert.equal(meta.get("version"), "1.0.3");
  assert.equal(meta.get("source_key"), "arabic_mokhtasar");
  for (const [key, value] of meta) assert.doesNotMatch(key + value, /sha|digest|hash/iu);
});

test("sqlite output matches the canonical quran_text schema and is never overwritten", () => {
  const dir = mkdtempSync(path.join(tmpdir(), "quranenc-tafsir-"));
  try {
    const info = findTranslation(parseTranslationList(LIST_FIXTURE), "arabic_mokhtasar");
    const outPath = path.join(dir, "ar.mukhtasar.sqlite");
    const suras = fullSuras();
    suras.set(1, (suras.get(1) ?? []).filter((v) => v.aya !== 2));
    const collected = collectVerses(suras);
    writeTafsirSqlite(outPath, collected.rows, sourceMetadata(info, IDENTITY));

    const db = new DatabaseSync(outPath, { readOnly: true });
    try {
      const schema = db.prepare("SELECT name, sql FROM sqlite_master WHERE name LIKE '%quran_text%' ORDER BY name").all();
      assert.deepEqual(
        schema.map((r) => ({ name: r.name, sql: r.sql })),
        [
          { name: "idx_quran_text_sura_aya", sql: "CREATE INDEX idx_quran_text_sura_aya ON quran_text (sura, aya)" },
          {
            name: "quran_text",
            sql: 'CREATE TABLE quran_text ("index" INTEGER PRIMARY KEY, sura INTEGER NOT NULL DEFAULT 0, aya INTEGER NOT NULL DEFAULT 0, text TEXT NOT NULL)',
          },
        ],
      );
      assert.equal(db.prepare("SELECT count(*) AS n FROM quran_text").get()?.n, 6236);
      assert.equal(db.prepare("SELECT text FROM quran_text WHERE sura = 1 AND aya = 2").get()?.text, "");
      assert.equal(db.prepare("SELECT text FROM quran_text WHERE \"index\" = 1").get()?.text, " t1:1 [1]");
      assert.equal(db.prepare("SELECT value FROM source_meta WHERE key = 'version'").get()?.value, "1.0.3");
      assert.equal(db.prepare("PRAGMA page_size").get()?.page_size, 4096);
    } finally {
      db.close();
    }

    const tuple = catalogueTuple(IDENTITY, info, statSync(outPath).size);
    assert.deepEqual(tuple.slice(0, 7), [
      "ar.mukhtasar",
      "Arabic",
      "ar",
      "rtl",
      "Al-Mukhtasar",
      "Tafsir Center for Quranic Studies",
      "quranenc/sqlite/ar.mukhtasar.sqlite",
    ]);
    assert.ok(tuple[7] > 0);
    assert.throws(() => writeTafsirSqlite(outPath, collected.rows, []), /immutable/u);
    assert.throws(() => writeTafsirSqlite(path.join(dir, "short.sqlite"), collected.rows.slice(1), []), /expected 6236 rows/u);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("cli requires a key and a well-formed new id", () => {
  assert.deepEqual(parseCliArgs(["arabic_mokhtasar", "--id=ar.mukhtasar", "--name", "Al-Mukhtasar"]), {
    key: "arabic_mokhtasar",
    id: "ar.mukhtasar",
    language: undefined,
    name: "Al-Mukhtasar",
    translator: undefined,
    outPath: undefined,
  });
  assert.throws(() => parseCliArgs(["arabic_mokhtasar"]), /--id is required/u);
  assert.throws(() => parseCliArgs(["arabic_mokhtasar", "--id", "Bad Id"]), /must look like/u);
  assert.throws(() => parseCliArgs(["--id", "ar.x"]), /usage/u);
  assert.throws(() => parseCliArgs(["k", "--id", "ar.x", "--force"]), /unknown option/u);
});
