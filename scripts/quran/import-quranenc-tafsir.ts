import { existsSync, mkdirSync, renameSync, rmSync, statSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const OUT_DIR = path.join(REPO_ROOT, "db", "quran", "translations", "quranenc", "sqlite");
const ARTIFACT_DIR = "quranenc/sqlite";
const API_BASE = "https://quranenc.com/api/v1";
const LIST_URL = API_BASE + "/translations/list/";
const SOURCE = "QuranEnc.com";
const SOURCE_URL = "https://quranenc.com/";
const LICENSE =
  "QuranEnc Terms of Use (quranenc.com): re-publishing permitted with attribution: credit QuranEnc.com and the translation publisher, cite the translation version, never alter the text, and update to the latest version when published.";
const HEADERS = Object.freeze({
  "User-Agent": "easyquran-data/1.0 (quranenc tafsir import)",
  Accept: "application/json",
});
const SURAH_COUNT = 114;
const VERSE_COUNT = 6236;
const SQLITE_PAGE_SIZE = 4096;
const CATALOGUE_ID = /^[a-z]{2,3}(\.[a-z0-9_-]+)+$/u;

export const AYAS_PER_SURA: readonly number[] = [
  7, 286, 200, 176, 120, 165, 206, 75, 129, 109, 123, 111, 43, 52, 99, 128, 111, 110, 98, 135, 112,
  78, 118, 64, 77, 227, 93, 88, 69, 60, 34, 30, 73, 54, 45, 83, 182, 88, 75, 85, 54, 53, 89, 59, 37,
  35, 38, 29, 18, 45, 60, 49, 62, 55, 78, 96, 29, 22, 24, 13, 14, 11, 11, 18, 12, 12, 30, 52, 52,
  44, 28, 28, 20, 56, 40, 31, 50, 40, 46, 42, 29, 19, 36, 25, 22, 17, 19, 26, 30, 20, 15, 21, 11,
  8, 8, 19, 5, 8, 8, 11, 11, 8, 3, 9, 5, 4, 7, 3, 6, 3, 5, 4, 5, 6,
];

export interface QuranEncTranslationInfo {
  readonly key: string;
  readonly direction: "ltr" | "rtl";
  readonly languageCode: string;
  readonly version: string;
  readonly lastUpdate: number;
  readonly title: string;
  readonly description: string;
}

export interface QuranEncVerse {
  readonly sura: number;
  readonly aya: number;
  readonly text: string;
}

export interface VerseKey {
  readonly sura: number;
  readonly aya: number;
}

export interface QuranTextRow {
  readonly index: number;
  readonly sura: number;
  readonly aya: number;
  readonly text: string;
}

export interface CollectedVerses {
  readonly rows: readonly QuranTextRow[];
  readonly present: number;
  readonly missing: readonly VerseKey[];
}

export interface ImportIdentity {
  readonly id: string;
  readonly language: string;
  readonly name: string;
  readonly translator: string;
}

export type CatalogueTuple = readonly [
  id: string,
  language: string,
  languageCode: string,
  direction: "ltr" | "rtl",
  name: string,
  translator: string,
  filePath: string,
  sizeBytes: number,
];

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function requireString(record: Record<string, unknown>, field: string, where: string): string {
  const value = record[field];
  if (typeof value !== "string") throw new Error(where + ": " + field + " is not a string");
  return value;
}

function optionalString(record: Record<string, unknown>, field: string): string {
  const value = record[field];
  return typeof value === "string" ? value : "";
}

function positiveInteger(value: unknown, field: string, where: string): number {
  const parsed = typeof value === "string" ? Number(value) : value;
  if (typeof parsed !== "number" || !Number.isInteger(parsed) || parsed < 1) {
    throw new Error(where + ": " + field + " is not a positive integer: " + JSON.stringify(value));
  }
  return parsed;
}

function parseDirection(value: string, where: string): "ltr" | "rtl" {
  if (value === "ltr" || value === "rtl") return value;
  throw new Error(where + ": bad direction " + JSON.stringify(value));
}

export function parseTranslationInfo(raw: unknown): QuranEncTranslationInfo {
  if (!isRecord(raw)) throw new Error("translation list entry is not an object");
  const key = requireString(raw, "key", "translation list entry");
  const where = "translation " + key;
  return {
    key,
    direction: parseDirection(requireString(raw, "direction", where), where),
    languageCode: requireString(raw, "language_iso_code", where),
    version: requireString(raw, "version", where),
    lastUpdate: positiveInteger(raw.last_update, "last_update", where),
    title: requireString(raw, "title", where),
    description: optionalString(raw, "description"),
  };
}

export function parseTranslationList(raw: unknown): readonly QuranEncTranslationInfo[] {
  if (!isRecord(raw) || !Array.isArray(raw.translations)) {
    throw new Error("translation list payload has no translations array");
  }
  return raw.translations.map((entry: unknown) => parseTranslationInfo(entry));
}

export function findTranslation(
  list: readonly QuranEncTranslationInfo[],
  key: string,
): QuranEncTranslationInfo {
  const found = list.find((entry) => entry.key === key);
  if (found === undefined) throw new Error("QuranEnc list has no translation key " + key);
  return found;
}

export function parseSuraPayload(raw: unknown, sura: number): readonly QuranEncVerse[] {
  const where = "sura " + sura;
  if (!isRecord(raw) || !Array.isArray(raw.result)) throw new Error(where + ": payload has no result array");
  const ayaCount = AYAS_PER_SURA[sura - 1];
  if (ayaCount === undefined) throw new Error(where + ": out of range");
  const seen = new Set<number>();
  return raw.result.map((entry: unknown) => {
    if (!isRecord(entry)) throw new Error(where + ": verse entry is not an object");
    const entrySura = positiveInteger(entry.sura, "sura", where);
    const aya = positiveInteger(entry.aya, "aya", where);
    if (entrySura !== sura) throw new Error(where + ": verse filed under sura " + entrySura);
    if (aya > ayaCount) throw new Error(where + ": aya " + aya + " exceeds " + ayaCount);
    if (seen.has(aya)) throw new Error(where + ": duplicate aya " + aya);
    seen.add(aya);
    return { sura, aya, text: requireString(entry, "translation", where + ":" + aya) };
  });
}

export function collectVerses(suras: ReadonlyMap<number, readonly QuranEncVerse[]>): CollectedVerses {
  const rows: QuranTextRow[] = [];
  const missing: VerseKey[] = [];
  let present = 0;
  let index = 0;
  for (let sura = 1; sura <= SURAH_COUNT; sura += 1) {
    const byAya = new Map((suras.get(sura) ?? []).map((verse) => [verse.aya, verse.text]));
    const ayaCount = AYAS_PER_SURA[sura - 1] ?? 0;
    for (let aya = 1; aya <= ayaCount; aya += 1) {
      index += 1;
      const text = byAya.get(aya);
      if (text === undefined || text.trim() === "") {
        missing.push({ sura, aya });
        rows.push({ index, sura, aya, text: text ?? "" });
        continue;
      }
      present += 1;
      rows.push({ index, sura, aya, text });
    }
  }
  return { rows, present, missing };
}

export function formatMissingRanges(missing: readonly VerseKey[]): string {
  const ranges: string[] = [];
  let start: VerseKey | undefined;
  let end: VerseKey | undefined;
  const flush = (): void => {
    if (start === undefined || end === undefined) return;
    const label = start.aya === end.aya ? start.sura + ":" + start.aya : start.sura + ":" + start.aya + "-" + end.aya;
    ranges.push(label);
  };
  for (const key of missing) {
    if (end !== undefined && key.sura === end.sura && key.aya === end.aya + 1) {
      end = key;
      continue;
    }
    flush();
    start = key;
    end = key;
  }
  flush();
  return ranges.join(", ");
}

export function formatReleaseDate(lastUpdate: number): string {
  return new Date(lastUpdate * 1000).toISOString().slice(0, 10);
}

export function formatVersion(info: QuranEncTranslationInfo): string {
  return "v" + info.version + " (" + formatReleaseDate(info.lastUpdate) + ")";
}

export function formatAttribution(info: QuranEncTranslationInfo): string {
  return info.title + ", " + formatVersion(info) + ". Source: " + SOURCE + " (" + SOURCE_URL + "translations/" + info.key + ")";
}

export function sourceMetadata(info: QuranEncTranslationInfo, identity: ImportIdentity): ReadonlyArray<readonly [string, string]> {
  return [
    ["id", identity.id],
    ["source", SOURCE],
    ["source_url", SOURCE_URL],
    ["source_api", API_BASE + "/translation/sura/" + info.key + "/{sura}"],
    ["source_key", info.key],
    ["source_title", info.title],
    ["source_description", info.description],
    ["version", info.version],
    ["last_update", formatReleaseDate(info.lastUpdate)],
    ["attribution", formatAttribution(info)],
    ["license", LICENSE],
    ["kind", "tafsir"],
  ];
}

export function writeTafsirSqlite(
  outPath: string,
  rows: readonly QuranTextRow[],
  metadata: ReadonlyArray<readonly [string, string]>,
): void {
  if (existsSync(outPath)) throw new Error(outPath + " already exists; artifacts are immutable, pick a new id");
  if (rows.length !== VERSE_COUNT) throw new Error("expected " + VERSE_COUNT + " rows, got " + rows.length);
  mkdirSync(path.dirname(outPath), { recursive: true });
  const tmpPath = outPath + ".partial";
  rmSync(tmpPath, { force: true });
  const db = new DatabaseSync(tmpPath);
  try {
    db.exec("PRAGMA page_size = " + SQLITE_PAGE_SIZE);
    db.exec("PRAGMA journal_mode = OFF");
    db.exec("PRAGMA synchronous = OFF");
    db.exec('CREATE TABLE quran_text ("index" INTEGER PRIMARY KEY, sura INTEGER NOT NULL DEFAULT 0, aya INTEGER NOT NULL DEFAULT 0, text TEXT NOT NULL)');
    db.exec("CREATE INDEX idx_quran_text_sura_aya ON quran_text (sura, aya)");
    db.exec("CREATE TABLE source_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)");
    const insertVerse = db.prepare('INSERT INTO quran_text ("index", sura, aya, text) VALUES (?, ?, ?, ?)');
    const insertMeta = db.prepare("INSERT INTO source_meta (key, value) VALUES (?, ?)");
    db.exec("BEGIN");
    for (const row of rows) insertVerse.run(row.index, row.sura, row.aya, row.text);
    for (const [key, value] of metadata) insertMeta.run(key, value);
    db.exec("COMMIT");
    db.exec("VACUUM");
    const check = db.prepare("PRAGMA integrity_check").get() as { integrity_check?: unknown } | undefined;
    if (check?.integrity_check !== "ok") throw new Error("integrity_check failed: " + JSON.stringify(check));
  } catch (error) {
    db.close();
    rmSync(tmpPath, { force: true });
    throw error;
  }
  db.close();
  renameSync(tmpPath, outPath);
}

export function catalogueTuple(
  identity: ImportIdentity,
  info: QuranEncTranslationInfo,
  sizeBytes: number,
): CatalogueTuple {
  return [
    identity.id,
    identity.language,
    info.languageCode,
    info.direction,
    identity.name,
    identity.translator,
    ARTIFACT_DIR + "/" + identity.id + ".sqlite",
    sizeBytes,
  ];
}

export function languageName(code: string): string {
  try {
    return new Intl.DisplayNames(["en"], { type: "language" }).of(code) ?? code;
  } catch {
    return code;
  }
}

async function fetchJson(url: string): Promise<unknown> {
  let lastError: unknown;
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    try {
      const response = await fetch(url, { headers: HEADERS });
      if (response.status === 404) throw new Error(url + ": 404");
      if (!response.ok) throw new Error(url + ": HTTP " + response.status);
      return (await response.json()) as unknown;
    } catch (error) {
      lastError = error;
      if (error instanceof Error && error.message.endsWith(": 404")) break;
      await new Promise((resolve) => setTimeout(resolve, attempt * 1000));
    }
  }
  throw lastError instanceof Error ? lastError : new Error(String(lastError));
}

interface CliOptions {
  readonly key: string;
  readonly id: string;
  readonly language: string | undefined;
  readonly name: string | undefined;
  readonly translator: string | undefined;
  readonly outPath: string | undefined;
}

export function parseCliArgs(args: readonly string[]): CliOptions {
  const values = new Map<string, string>();
  const positional: string[] = [];
  const flags = new Set(["--id", "--language", "--name", "--translator", "--out"]);
  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index] ?? "";
    if (arg === "--") continue;
    if (!arg.startsWith("--")) {
      positional.push(arg);
      continue;
    }
    const eq = arg.indexOf("=");
    const flag = eq === -1 ? arg : arg.slice(0, eq);
    if (!flags.has(flag)) throw new Error("unknown option " + arg);
    const value = eq === -1 ? args[(index += 1)] : arg.slice(eq + 1);
    if (value === undefined || value === "") throw new Error(flag + " requires a value");
    if (values.has(flag)) throw new Error(flag + " given more than once");
    values.set(flag, value);
  }
  if (positional.length !== 1 || positional[0] === undefined) {
    throw new Error("usage: import-quranenc-tafsir.ts <quranenc_key> --id <catalogue id> [--language L] [--name N] [--translator T] [--out path]");
  }
  const id = values.get("--id");
  if (id === undefined) throw new Error("--id is required (a new, never-published catalogue id)");
  if (!CATALOGUE_ID.test(id)) throw new Error("--id must look like <iso>.<slug>, got " + id);
  return {
    key: positional[0],
    id,
    language: values.get("--language"),
    name: values.get("--name"),
    translator: values.get("--translator"),
    outPath: values.get("--out"),
  };
}

function log(message: string): void {
  process.stdout.write(message + "\n");
}

async function main(): Promise<void> {
  const options = parseCliArgs(process.argv.slice(2));
  const outPath = path.resolve(options.outPath ?? path.join(OUT_DIR, options.id + ".sqlite"));
  if (existsSync(outPath)) throw new Error(outPath + " already exists; artifacts are immutable, pick a new id");
  const info = findTranslation(parseTranslationList(await fetchJson(LIST_URL)), options.key);
  log("QuranEnc " + info.key + ": " + info.title + " " + formatVersion(info));
  const suras = new Map<number, readonly QuranEncVerse[]>();
  for (let sura = 1; sura <= SURAH_COUNT; sura += 1) {
    suras.set(sura, parseSuraPayload(await fetchJson(API_BASE + "/translation/sura/" + info.key + "/" + sura), sura));
    if (sura % 19 === 0) log("  fetched " + sura + "/" + SURAH_COUNT);
  }
  const collected = collectVerses(suras);
  const identity: ImportIdentity = {
    id: options.id,
    language: options.language ?? languageName(info.languageCode),
    name: options.name ?? info.title,
    translator: options.translator ?? info.title,
  };
  writeTafsirSqlite(outPath, collected.rows, sourceMetadata(info, identity));
  const sizeBytes = statSync(outPath).size;
  log("");
  log("wrote " + path.relative(REPO_ROOT, outPath));
  log("verses: " + collected.present + "/" + VERSE_COUNT + " present, " + collected.missing.length + " missing");
  if (collected.missing.length > 0) log("missing (stored as empty text): " + formatMissingRanges(collected.missing));
  log("bytes: " + sizeBytes);
  log("attribution: " + formatAttribution(info));
  log("");
  log("translations.json tuple:");
  log(JSON.stringify(catalogueTuple(identity, info, sizeBytes), null, 2));
  log("");
  log("TAFSIR_TRANSLATION_IDS entry (web text-marks.ts + native text_marks.rs):");
  log(JSON.stringify(identity.id));
  log("");
  log("publish: add the tuple + allow-list entry, then bun run quran:upload -- --dry-run, then bun run quran:upload");
}

const isMain =
  process.argv[1] !== undefined && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main().catch((error: unknown) => {
    process.stderr.write("import-quranenc-tafsir: " + (error instanceof Error ? error.message : String(error)) + "\n");
    process.exit(1);
  });
}
