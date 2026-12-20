import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { RangeKind } from "#lib/data/quran-data.js";
import { OpenerKind, OpenerPackaging, QuranScript } from "#lib/data/quran-types.js";
import type { Ayah } from "#lib/data/quran-types.js";
import { RESPONSE_CAP } from "#lib/quran/fetch.js";
import { QURAN_DATA } from "#lib/server/quran-data.js";
import { loadTranslationRangeData } from "#lib/server/quran-translation-page.js";
import { clearTranslationRangeCache } from "#lib/server/translation-range-cache.js";

const internalEnv = vi.hoisted(() => ({
  INTERNAL_QURAN_API_BASE: "https://api.test",
  INTERNAL_QURAN_API_TOKEN: undefined as string | undefined,
}));

vi.mock("$app/env/private", () => ({
  get INTERNAL_QURAN_API_BASE() {
    return internalEnv.INTERNAL_QURAN_API_BASE;
  },
  get INTERNAL_QURAN_API_TOKEN() {
    return internalEnv.INTERNAL_QURAN_API_TOKEN;
  },
  OWNER_SOURCE_URL: undefined,
}));

vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: undefined,
  PUBLIC_QURAN_API_BASE: "https://public.test",
  PUBLIC_ENV: "local",
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

const SOURCE_ID = "en.sahih";

beforeEach(() => {
  clearTranslationRangeCache();
});

function translationNorm(surah: number) {
  return {
    surah,
    sourceId: SOURCE_ID,
    script: QuranScript.Translation,
    sourceProfile: `translation:${SOURCE_ID}`,
    packaging: OpenerPackaging.Absent,
    openerKind: OpenerKind.None,
    openerText: null,
    openerEndScalar: 0,
    bodyStartScalar: 0,
  };
}

function must<T>(value: T | null | undefined, label = "expected value"): T {
  if (value === null || value === undefined) throw new Error(label);
  return value;
}

function wireChunk(from: number, to: number) {
  const ayahs: Ayah[] = [];
  const bySurah = new Set<number>();
  for (let g = from; g <= to; g++) {
    const verseKey = must(QURAN_DATA.verseKeyAtGlobal(g));
    const [surah, ayah] = verseKey.split(":").map(Number) as [number, number];
    ayahs.push({ key: verseKey, surah, ayah, globalIndex: g, text: `t${g}` });
    bySurah.add(surah);
  }
  const normalizations = [...bySurah].map((s) => translationNorm(s));
  return { data: { ayahs, normalizations } };
}

function makeFetcher() {
  const calls: Array<{ from: number; to: number }> = [];
  const fetcher = vi.fn((url: string) => {
    const u = new URL(url);
    const from = Number(u.searchParams.get("from"));
    const to = Number(u.searchParams.get("to"));
    calls.push({ from, to });
    return Promise.resolve({
      ok: true,
      status: 200,
      json: () => Promise.resolve(wireChunk(from, to)),
    } as Response);
  });
  return { fetcher, calls };
}

describe("loadTranslationRangeData juz chunking through the SSR loader", () => {
  it("rejects an unregistered baked source before requesting Quran content", async () => {
    const fetcher = vi.fn();

    await expect(loadTranslationRangeData("page", 1, "xx", "missing", fetcher)).rejects.toMatchObject({ status: 404 });
    expect(fetcher).not.toHaveBeenCalled();
  });

  it.each([19, 23, 27, 29, 30])(
    "juz %i (oversized) chunks to <=2 cap-sized requests with no truncation",
    async (juz) => {
      const entry = must(QURAN_DATA.rangeByIndex(RangeKind.Juz, juz));
      const count = entry.endGlobal - entry.startGlobal + 1;
      expect(count).toBeGreaterThan(RESPONSE_CAP);

      const { fetcher, calls } = makeFetcher();
      const result = await loadTranslationRangeData("juz", juz, "en", "sahih", fetcher);

      expect(calls).toHaveLength(2);
      for (const { from, to } of calls) {
        expect(to - from + 1).toBeLessThanOrEqual(RESPONSE_CAP);
      }
      expect(must(calls[0]).from).toBe(entry.startGlobal);
      expect(must(calls.at(-1)).to).toBe(entry.endGlobal);
      expect(must(calls[1]).from).toBe(must(calls[0]).to + 1);

      expect(result.kind).toBe("juz");
      expect(result.index).toBe(juz);
      expect(result.startGlobal).toBe(entry.startGlobal);
      expect(result.endGlobal).toBe(entry.endGlobal);
      expect(result.ayahs).toHaveLength(count);
      expect(must(result.ayahs[0]).globalIndex).toBe(entry.startGlobal);
      expect(must(result.ayahs.at(-1)).globalIndex).toBe(entry.endGlobal);
      for (let i = 1; i < result.ayahs.length; i++) {
        expect(must(result.ayahs[i]).globalIndex).toBe(must(result.ayahs[i - 1]).globalIndex + 1);
      }

      const represented = new Set(result.ayahs.map((a) => a.surah));
      expect(result.normalizations).toHaveLength(represented.size);
      expect(result.surahs.map((s) => s.num).sort((a, b) => a - b)).toEqual([...represented].sort((a, b) => a - b));
    },
  );

  it("serves an in-cap juz as a single unchunked request", async () => {
    const entry = must(QURAN_DATA.rangeByIndex(RangeKind.Juz, 1));
    expect(entry.endGlobal - entry.startGlobal + 1).toBeLessThanOrEqual(RESPONSE_CAP);

    const { fetcher, calls } = makeFetcher();
    const result = await loadTranslationRangeData("juz", 1, "en", "sahih", fetcher);

    expect(calls).toHaveLength(1);
    expect(result.ayahs).toHaveLength(entry.endGlobal - entry.startGlobal + 1);
    expect(must(result.ayahs[0]).globalIndex).toBe(entry.startGlobal);
    expect(must(result.ayahs.at(-1)).globalIndex).toBe(entry.endGlobal);
  });
});

describe("SSR translation range per-chunk coordinate validation", () => {
  function wireChunkBadCoordinate(from: number, to: number) {
    const chunk = wireChunk(from, to);
    const body = chunk.data;
    const target = must(body.ayahs[1]);
    const wrongAyah = target.ayah + 5;
    body.ayahs[1] = { ...target, ayah: wrongAyah, key: `${target.surah}:${wrongAyah}` };
    return body;
  }

  it("rejects a chunk whose (surah,ayah) disagrees with globalIndex (no partial render)", async () => {
    const entry = must(QURAN_DATA.rangeByIndex(RangeKind.Juz, 1));
    const body = wireChunkBadCoordinate(entry.startGlobal, entry.endGlobal);

    const fetcher = vi.fn(() =>
      Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ data: { ayahs: body.ayahs, normalizations: body.normalizations } }),
      } as Response),
    );

    const result = await loadTranslationRangeData("juz", 1, "en", "sahih", fetcher);

    expect(result.ayahs).toHaveLength(0);
    expect(result.normalizations).toHaveLength(0);
  });

  it("accepts an otherwise-identical chunk whose coordinates agree with globalIndex", async () => {
    const entry = must(QURAN_DATA.rangeByIndex(RangeKind.Juz, 1));
    const { fetcher } = makeFetcher();
    const result = await loadTranslationRangeData("juz", 1, "en", "sahih", fetcher);
    expect(result.ayahs).toHaveLength(entry.endGlobal - entry.startGlobal + 1);
  });
});

describe("SSR internal token gating on the resolved API base", () => {
  const savedBase = internalEnv.INTERNAL_QURAN_API_BASE;
  const savedToken = internalEnv.INTERNAL_QURAN_API_TOKEN;

  afterEach(() => {
    internalEnv.INTERNAL_QURAN_API_BASE = savedBase;
    internalEnv.INTERNAL_QURAN_API_TOKEN = savedToken;
  });

  function headerCapturingFetcher() {
    const seen = new Headers();
    const fetcher = vi.fn((url: string, init?: RequestInit) => {
      const u = new URL(url);
      const from = Number(u.searchParams.get("from"));
      const to = Number(u.searchParams.get("to"));
      if (init?.headers) for (const [k, v] of new Headers(init.headers)) seen.set(k, v);
      return Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve(wireChunk(from, to)),
      } as Response);
    });
    return { fetcher, seen };
  }

  it("attaches the internal token when INTERNAL_QURAN_API_BASE is set", async () => {
    internalEnv.INTERNAL_QURAN_API_BASE = "https://api.test";
    internalEnv.INTERNAL_QURAN_API_TOKEN = "secret-token";
    const { fetcher, seen } = headerCapturingFetcher();
    await loadTranslationRangeData("juz", 1, "en", "sahih", fetcher);
    expect(seen.get("x-easyquran-internal-token")).toBe("secret-token");
  });

  it("sends NO internal token when INTERNAL_QURAN_API_BASE is unset (public fallback)", async () => {
    internalEnv.INTERNAL_QURAN_API_BASE = "";
    internalEnv.INTERNAL_QURAN_API_TOKEN = "secret-token";
    const { fetcher, seen } = headerCapturingFetcher();
    await loadTranslationRangeData("juz", 1, "en", "sahih", fetcher);
    expect(seen.has("x-easyquran-internal-token")).toBe(false);
    expect(seen.get("x-easyquran-internal-token")).toBeNull();
  });
});
