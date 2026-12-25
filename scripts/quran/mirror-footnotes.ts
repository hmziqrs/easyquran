import { appendFileSync, mkdirSync } from "node:fs";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { qulNoteIds, qulNotePages } from "./footnotes-mirrors.ts";
import { QUL_NOTES_MIRROR, qulSources } from "./footnotes-sources.ts";

const USER_AGENT = "footnote-mirror/1.0";
const CONCURRENCY = 3;
const ATTEMPTS = 6;
const TIMEOUT_MS = 120_000;

async function politeFetch(url: string): Promise<string | null> {
  for (let attempt = 1; attempt <= ATTEMPTS; attempt += 1) {
    let wait = 1000 * 2 ** attempt;
    try {
      const response = await fetch(url, {
        headers: { "user-agent": USER_AGENT },
        signal: AbortSignal.timeout(TIMEOUT_MS),
      });
      if (response.status === 404) return "";
      if (response.ok) return await response.text();
      if (response.status === 403) {
        process.stderr.write(`${url}: HTTP 403, the site refuses this mirror; stopping\n`);
        process.exit(1);
      }
      wait = Math.max(wait, Number(response.headers.get("retry-after") ?? 0) * 1000);
      process.stderr.write(`${url}: HTTP ${response.status} (attempt ${attempt})\n`);
    } catch (error) {
      process.stderr.write(`${url}: ${String(error)} (attempt ${attempt})\n`);
    }
    await sleep(wait);
  }
  return null;
}

async function runPool<T>(values: readonly T[], worker: (value: T) => Promise<void>): Promise<void> {
  let next = 0;
  async function runWorker(): Promise<void> {
    while (next < values.length) {
      const value = values[next] as T;
      next += 1;
      await worker(value);
    }
  }
  await Promise.all(Array.from({ length: CONCURRENCY }, runWorker));
}

mkdirSync(path.dirname(QUL_NOTES_MIRROR), { recursive: true });
const cached = qulNotePages();
const wanted = qulNoteIds(qulSources()).filter((id) => !cached.has(id));
process.stdout.write(`QUL notes cached: ${cached.size}; to fetch: ${wanted.length}\n`);
let done = 0;
let failed = 0;
await runPool(wanted, async (id) => {
  const body = await politeFetch(`https://qul.tarteel.ai/foot_notes/${id}`);
  if (body === null) failed += 1;
  else appendFileSync(QUL_NOTES_MIRROR, `${JSON.stringify({ id, body })}\n`);
  done += 1;
  if (done % 2000 === 0) process.stdout.write(`${done}/${wanted.length}\n`);
});
process.stdout.write(`done; failed: ${failed}\n`);
if (failed > 0) process.exitCode = 1;
