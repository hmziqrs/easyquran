import { describe, expect, it, vi } from "vitest";

import { HIZB_COUNT } from "#lib/data/mushaf-divisions.js";
import { RANGE_COUNTS, RangeKind } from "#lib/data/quran-data.js";
import { QURAN_DATA } from "#lib/server/quran-data.js";

import { GET } from "#src/routes/sitemap-0.xml/+server.js";

vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: undefined,
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

const QURAN_DATA_SURAH_COUNT = QURAN_DATA.surahs.length;

function locs(xml: string): string[] {
  return [...xml.matchAll(/<loc>([^<]+)<\/loc>/g)].map((match) => match[1] ?? "");
}

const MARKETING_LOCS = new Set([
  "https://easyquran.fyi/",
  "https://easyquran.fyi/ar/",
  "https://easyquran.fyi/about",
  "https://easyquran.fyi/faq",
  "https://easyquran.fyi/contact",
  "https://easyquran.fyi/changelog",
  "https://easyquran.fyi/privacy",
  "https://easyquran.fyi/terms",
  "https://easyquran.fyi/dmca",
]);

function readerLocsOf(xml: string): string[] {
  return locs(xml).filter((href) => !MARKETING_LOCS.has(href));
}

describe("localized sitemap", { timeout: 30_000 }, () => {
  it("emits only published marketing locale-page pairs", async () => {
    const xml = await GET().text();
    const urls = locs(xml);

    expect(urls).toContain("https://easyquran.fyi/");
    expect(urls).toContain("https://easyquran.fyi/ar/");
    expect(urls).toContain("https://easyquran.fyi/about");
    expect(urls).not.toContain("https://easyquran.fyi/ar/about");
    expect(xml).toContain('<xhtml:link rel="alternate" hreflang="ar" href="https://easyquran.fyi/ar/"/>');
    expect(xml).toContain('<xhtml:link rel="alternate" hreflang="x-default" href="https://easyquran.fyi/"/>');
  });

  it("submits exactly the indexable reader set and never a dead spelling", async () => {
    const xml = await GET().text();
    const readerLocs = readerLocsOf(xml);

    const expectedReaderLocs =
      QURAN_DATA_SURAH_COUNT + RANGE_COUNTS[RangeKind.Page] + RANGE_COUNTS[RangeKind.Juz] + HIZB_COUNT + 3;
    expect(readerLocs).toHaveLength(expectedReaderLocs);
    expect(readerLocs.every((href) => href.startsWith("https://easyquran.fyi/"))).toBe(true);
    expect(readerLocs.some((href) => href.includes("/app"))).toBe(false);
    expect(readerLocs.some((href) => href.includes("/en/"))).toBe(false);
    expect(readerLocs).toContain("https://easyquran.fyi/juz");
    expect(readerLocs).toContain("https://easyquran.fyi/surah");
    expect(readerLocs).toContain("https://easyquran.fyi/pages");
  });

  it("carries no surah-local page or rubʿ locs and the full hizb family", async () => {
    const xml = await GET().text();
    const readerLocs = readerLocsOf(xml);

    expect(readerLocs.some((href) => /\/(?!page\/)[^/]+\/page\/\d+$/.test(new URL(href).pathname))).toBe(false);
    for (let hizb = 1; hizb <= HIZB_COUNT; hizb += 8) {
      expect(readerLocs).toContain(`https://easyquran.fyi/hizb/${hizb}`);
    }
    expect(readerLocs.some((href) => new URL(href).pathname.startsWith("/rub/"))).toBe(false);
    expect(readerLocs).toContain("https://easyquran.fyi/juz/30");
  });

  it("carries the en/ar/x-default UI-locale hreflang triple on every reader url", async () => {
    const xml = await GET().text();
    const readerLocs = readerLocsOf(xml);
    expect(readerLocs.length).toBeGreaterThan(800);
    for (const loc of readerLocs) {
      const block = xml.split("<url>").find((candidate) => candidate.includes(`<loc>${loc}</loc>`));
      expect(block, `missing block for ${loc}`).toBeDefined();
      expect(block).toContain(`<xhtml:link rel="alternate" hreflang="en" href="${loc}"/>`);
      expect(block).toContain(
        `<xhtml:link rel="alternate" hreflang="ar" href="https://easyquran.fyi/ar${new URL(loc).pathname}"/>`,
      );
      expect(block).toContain(`<xhtml:link rel="alternate" hreflang="x-default" href="${loc}"/>`);
    }
    expect(xml).not.toMatch(/<loc>https:\/\/easyquran\.fyi\/[^<]*\/t\//);
    expect(xml).not.toMatch(/hreflang="ar" href="https:\/\/easyquran\.fyi\/ar\/[^"]*\/t\//);
    expect(xml).not.toMatch(/https:\/\/easyquran\.fyi\/en\/[^<"]+\.(?:md|txt)/);
    expect(xml).not.toMatch(/https:\/\/easyquran\.fyi\/app[^<"]*/);
  });
});
