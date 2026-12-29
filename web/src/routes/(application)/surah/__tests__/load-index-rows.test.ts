import { readFileSync } from "node:fs";
import path from "node:path";

import { afterEach, describe, expect, it, vi } from "vitest";

import { resetQuranDataForTests } from "#lib/data/quran-data-client.js";

import { juzRows } from "#src/routes/(application)/juz/juz-rows.js";
import { pageRows } from "#src/routes/(application)/pages/page-rows.js";
import { loadIndexRows } from "#src/routes/(application)/surah/load-index-rows.js";
import { surahRows } from "#src/routes/(application)/surah/surah-rows.js";

const snapshot = readFileSync(path.resolve(process.cwd(), "static/quran-meta/quran-data.json"), "utf8");

afterEach(() => {
  vi.unstubAllGlobals();
  resetQuranDataForTests();
});

describe("index rows offline", () => {
  it("come from the precached snapshot when the rows request fails", async () => {
    vi.stubGlobal("fetch", () => Promise.resolve(new Response(snapshot)));
    const offline = () => Promise.reject(new TypeError("offline"));

    await expect(loadIndexRows(offline, "/surah/rows.json", surahRows)).resolves.toHaveLength(114);
    await expect(loadIndexRows(offline, "/juz/rows.json", juzRows)).resolves.toHaveLength(30);
    await expect(loadIndexRows(offline, "/pages/rows.json", pageRows)).resolves.toHaveLength(604);
  });
});
