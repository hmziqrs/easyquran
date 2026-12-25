/// <reference types="node" />

import { existsSync } from "node:fs";
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { WORD_MEANING_SOURCES } from "../../web/src/lib/quran/words/meaning-sources.ts";

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
export const RAW_ROOT = path.join(REPO_ROOT, "db", "quran", "words", "raw");
const API_BASE = "https://api.quran.com/api/v4/verses/by_chapter";
const HEADERS = Object.freeze({ "User-Agent": "easyquran-artifact-builder", Accept: "application/json" });
const CONCURRENCY = 2;
const ATTEMPTS = 6;
const SURAHS = 114;

export function rawPath(language: string, surah: number): string {
  return path.join(RAW_ROOT, language, `${surah}.json`);
}

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, ms);
  });
}

function assertComplete(body: string, surah: number): void {
  const payload = JSON.parse(body) as { verses?: unknown[]; pagination?: { total_records?: number } };
  const total = payload.pagination?.total_records;
  if (!Array.isArray(payload.verses) || payload.verses.length !== total) {
    throw new Error(`surah ${surah}: got ${payload.verses?.length} verses of ${total}`);
  }
}

async function download(language: string, surah: number): Promise<string> {
  const url = `${API_BASE}/${surah}?words=true&language=${language}&word_fields=text_uthmani&per_page=300`;
  for (let attempt = 1; ; attempt += 1) {
    try {
      const response = await fetch(url, { headers: HEADERS, signal: AbortSignal.timeout(60_000) });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const body = await response.text();
      assertComplete(body, surah);
      return body;
    } catch (error) {
      if (attempt === ATTEMPTS) throw new Error(`fetch failed (${url}): ${String(error)}`);
      await delay(1000 * 2 ** (attempt - 1));
    }
  }
}

async function mirrorOne(language: string, surah: number): Promise<boolean> {
  const target = rawPath(language, surah);
  if (existsSync(target)) {
    assertComplete(await readFile(target, "utf8"), surah);
    return false;
  }
  const body = await download(language, surah);
  await mkdir(path.dirname(target), { recursive: true });
  await writeFile(`${target}.part`, body);
  await rename(`${target}.part`, target);
  await delay(250);
  return true;
}

async function main(): Promise<void> {
  const queue = WORD_MEANING_SOURCES.flatMap((source) =>
    Array.from({ length: SURAHS }, (_, index) => ({ language: source.meaningLanguage, surah: index + 1 })),
  );
  const total = queue.length;
  let fetched = 0;
  async function worker(): Promise<void> {
    for (let job = queue.shift(); job !== undefined; job = queue.shift()) {
      if (await mirrorOne(job.language, job.surah)) fetched += 1;
      if (job.surah === SURAHS) process.stdout.write(`${job.language}: done\n`);
    }
  }
  await Promise.all(Array.from({ length: CONCURRENCY }, () => worker()));
  process.stdout.write(`mirror-words: ${total} responses cached, ${fetched} fetched now\n`);
}

if (process.argv[1] !== undefined && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main();
}
