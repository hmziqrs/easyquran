import { afterEach, describe, expect, it, vi } from "vitest";

import { SearchProvider } from "#lib/quran/search/types.js";

vi.mock("#lib/config/site.js", () => ({ QURAN: { apiBase: "https://api.test/quran" } }));

const forwarded = vi.fn();
const searchMock = vi.fn().mockResolvedValue({
  query: "x",
  total: 0,
  limit: 20,
  offset: 0,
  results: [],
  source: SearchProvider.Api,
});

vi.mock("#lib/quran/api-client.js", () => ({
  quranApi: { search: (...a: unknown[]): unknown => searchMock(...a) },
}));

vi.mock("#lib/quran/worker-client.js", () => ({
  quranWorker: { ready: false, search: vi.fn() },
}));

vi.mock("#lib/data/quran-data-client.js", () => ({
  loadQuranData: () =>
    Promise.resolve({
      surahs: [{ num: 1, name: "Fatiha", arabic: "الفاتحة", startGlobal: 0 }],
      globalIndexOf: (surah: number, ayah: number) => {
        forwarded();
        return surah === 1 ? ayah - 1 : -1;
      },
    }),
}));

import { quranSearch } from "#lib/quran/search.js";

describe("quranSearch api fallback", () => {
  afterEach(() => vi.clearAllMocks());

  it("forwards the coordinate validator to quranApi.search when the worker is not ready", async () => {
    await quranSearch("x");
    expect(searchMock).toHaveBeenCalledTimes(1);
    const args = must(searchMock.mock.calls[0]);
    const validate = args[3];
    expect(validate).toBeInstanceOf(Function);
    const validator = validate as (g: number, s: number, a: number) => boolean;
    expect(validator(0, 1, 1)).toBe(true);
    expect(validator(99, 1, 1)).toBe(false);
    expect(forwarded).toHaveBeenCalled();
  });
});

function must<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error("expected defined value");
  return value;
}
