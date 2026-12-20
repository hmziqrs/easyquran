import type { Ayah, QuranRangeText, SurahNormalization } from "#lib/data/quran-types.js";

import { type JsonDocument, MalformedDataError, RESPONSE_CAP, RANGE_CHUNK_TIMEOUT_MS } from "./fetch";
import { unwrapEnvelope } from "./wire";

export type RangeJsonFetcher = (url: string, init?: RequestInit & { timeout?: number }) => Promise<JsonDocument>;

export interface RangeFetchOptions {
  base: string;
  source: string;
  from: number;
  to: number;
  decode: (raw: JsonDocument) => QuranRangeText | null;
  fetchImpl: RangeJsonFetcher;
  signal?: AbortSignal;
}

export function planRangeChunks(from: number, to: number): Array<[number, number]> {
  if (!Number.isSafeInteger(from) || !Number.isSafeInteger(to) || from < 1 || to < from) {
    throw new MalformedDataError("invalid range bounds");
  }
  const count = to - from + 1;
  if (count <= RESPONSE_CAP) return [[from, to]];
  if (count > 2 * RESPONSE_CAP) throw new MalformedDataError("range exceeds max chunk count");
  const mid = from + RESPONSE_CAP - 1;
  return [
    [from, mid],
    [mid + 1, to],
  ];
}

function sameNormalization(a: SurahNormalization, b: SurahNormalization): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

function mergeNormalizations(
  target: Map<number, SurahNormalization>,
  incoming: readonly SurahNormalization[],
): boolean {
  for (const norm of incoming) {
    const existing = target.get(norm.surah);
    if (existing) {
      if (!sameNormalization(existing, norm)) return false;
    } else {
      target.set(norm.surah, norm);
    }
  }
  return true;
}

function appendChunk(
  chunk: QuranRangeText,
  bound: [number, number],
  expected: number,
  ayahs: Ayah[],
  normBySurah: Map<number, SurahNormalization>,
): number | null {
  const [from, to] = bound;
  if (chunk.ayahs.length !== to - from + 1) return null;
  const first = chunk.ayahs[0];
  const last = chunk.ayahs.at(-1);
  if (!first || !last || first.globalIndex !== from || last.globalIndex !== to) return null;
  let nextExpected = expected;
  for (const ayah of chunk.ayahs) {
    if (ayah.globalIndex !== nextExpected) return null;
    ayahs.push(ayah);
    nextExpected++;
  }
  if (!mergeNormalizations(normBySurah, chunk.normalizations)) return null;
  return nextExpected;
}

export function stitchRangeChunks(chunks: QuranRangeText[], bounds: Array<[number, number]>): QuranRangeText | null {
  const firstBound = bounds[0];
  if (!firstBound) return null;
  const ayahs: Ayah[] = [];
  const normBySurah = new Map<number, SurahNormalization>();
  let expected = firstBound[0];
  for (let i = 0; i < chunks.length; i++) {
    const chunk = chunks[i];
    const bound = bounds[i];
    if (!chunk || !bound) return null;
    const nextExpected = appendChunk(chunk, bound, expected, ayahs, normBySurah);
    if (nextExpected === null) return null;
    expected = nextExpected;
  }
  const represented = new Set(ayahs.map((a) => a.surah));
  if (represented.size !== normBySurah.size) return null;
  for (const num of normBySurah.keys()) if (!represented.has(num)) return null;
  return { ayahs, normalizations: [...normBySurah.values()] };
}

export async function fetchRangeChunks(opts: RangeFetchOptions): Promise<QuranRangeText> {
  const bounds = planRangeChunks(opts.from, opts.to);
  const chunks: QuranRangeText[] = [];
  for (const [from, to] of bounds) {
    const url = `${opts.base}/sources/${opts.source}/range?from=${from}&to=${to}`;
    const body = await opts.fetchImpl(url, {
      headers: { accept: "application/json" },
      signal: opts.signal,
      timeout: RANGE_CHUNK_TIMEOUT_MS,
    });
    const decoded = opts.decode(unwrapEnvelope(body) as JsonDocument);
    if (!decoded) throw new MalformedDataError("malformed range chunk");
    chunks.push(decoded);
  }
  const stitched = stitchRangeChunks(chunks, bounds);
  if (!stitched) throw new MalformedDataError("range stitch failed");
  return stitched;
}
