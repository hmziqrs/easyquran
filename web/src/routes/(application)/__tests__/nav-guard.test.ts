import { describe, expect, it } from "vitest";

import {
  globalPagePathFor,
  hizbPathFor,
  juzPathFor,
  routeContextFromParams,
  snippetPathFor,
  surahAyahPathFor,
  surahPathFor,
  surahRouteContext,
  translationIdFromSegments,
} from "#lib/data/quran.js";
import { readerHrefFor } from "#lib/i18n/reader.js";

const ARABIC_ONLY_HELPERS = /\bsurahPath\b|\bsurahLocalPagePath\b|\bsurahAyahPath\b/;
const NAV_SIGNAL = /(?:\bhref\s*=|\bgoto\s*\(|\bresolve\s*\()/;

const HAND_BUILT_APP_LITERAL = /\/app(?!lication)(?!\/\$\{string\})/u;
const HAND_BUILT_RESERVED_SEGMENT = /(?:^|["'`+\s(])\/(?:page|juz|hizb|rub|t|azkar)\/(?!page\/)(?![a-z0-9-]*\/t\/)/u;

const components: Record<string, string> = {
  ...import.meta.glob<string>("#src/routes/\\(application\\)/**/*.svelte", {
    query: "?raw",
    import: "default",
    eager: true,
  }),
  ...import.meta.glob<string>("#lib/components/**/*.svelte", {
    query: "?raw",
    import: "default",
    eager: true,
  }),
  ...import.meta.glob<string>("#lib/search/**/*.ts", {
    query: "?raw",
    import: "default",
    eager: true,
  }),
  ...import.meta.glob<string>("#lib/home/**/*.{svelte,ts}", {
    query: "?raw",
    import: "default",
    eager: true,
  }),
  ...import.meta.glob<string>("#lib/sessions/**/*.{svelte,ts}", {
    query: "?raw",
    import: "default",
    eager: true,
  }),
};

function stripComments(src: string): string {
  return src
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:])\/\/[^\n]*/g, "$1");
}

function handBuiltNavHits(src: string): string[] {
  const hits: string[] = [];
  for (const line of stripComments(src).split("\n")) {
    if (!NAV_SIGNAL.test(line)) continue;
    if (HAND_BUILT_APP_LITERAL.test(line) || HAND_BUILT_RESERVED_SEGMENT.test(line)) {
      hits.push(line.trim());
    }
  }
  return hits;
}

describe("reader navigation regression guard", () => {
  it("the centralized route-aware helpers are exported from #lib/data/quran.js", () => {
    expect(surahPathFor).toBeInstanceOf(Function);
    expect(surahAyahPathFor).toBeInstanceOf(Function);
    expect(globalPagePathFor).toBeInstanceOf(Function);
    expect(juzPathFor).toBeInstanceOf(Function);
    expect(hizbPathFor).toBeInstanceOf(Function);
    expect(surahRouteContext).toBeInstanceOf(Function);
  });

  it("no component or palette source references the Arabic-only path helpers directly", () => {
    expect(Object.keys(components).filter((path) => path.includes("/routes/(application)/"))).not.toEqual([]);
    for (const [path, src] of Object.entries(components)) {
      expect(src, `Arabic-only helper used in ${path} -> use a *For(ctx, ...) helper instead`).not.toMatch(
        ARABIC_ONLY_HELPERS,
      );
    }
  });

  it("the guard regex never matches the *For variants (false-positive check)", () => {
    expect(ARABIC_ONLY_HELPERS.test("surahPathFor")).toBe(false);
    expect(ARABIC_ONLY_HELPERS.test("surahAyahPathFor")).toBe(false);
    expect(ARABIC_ONLY_HELPERS.test("surahLocalPagePathFor")).toBe(false);
    expect(ARABIC_ONLY_HELPERS.test("const x = surahLocalPagePath")).toBe(true);
  });
});

describe("route components never hand-build navigation path literals", () => {
  it("no component or palette source hand-builds a reader url used by href/goto/resolve", () => {
    for (const [path, src] of Object.entries(components)) {
      expect(
        handBuiltNavHits(src),
        `Hand-built navigation literal in ${path} -> use juzPathFor/globalPagePathFor/surah*For(ctx, ...) instead`,
      ).toEqual([]);
    }
  });

  it("the literal /app guard flags the dead scheme's spellings", () => {
    expect(HAND_BUILT_APP_LITERAL.test('href="/app/surah"')).toBe(true);
    expect(HAND_BUILT_APP_LITERAL.test("goto(`/app/juz/${n}`)")).toBe(true);
    expect(HAND_BUILT_APP_LITERAL.test('href="/application-form"')).toBe(false);
  });

  it("the literal /app guard ignores the template-literal type placeholder", () => {
    expect(HAND_BUILT_APP_LITERAL.test("function f(): `/app/${string}` {")).toBe(false);
    expect(HAND_BUILT_APP_LITERAL.test("function g(x: `/app/${string}` | null): void {}")).toBe(false);
  });

  it("the reserved-segment guard flags hand-built range/translation literals", () => {
    expect(HAND_BUILT_RESERVED_SEGMENT.test('href={"/page/" + n}')).toBe(true);
    expect(HAND_BUILT_RESERVED_SEGMENT.test("goto(`/juz/${n}`)")).toBe(true);
    expect(HAND_BUILT_RESERVED_SEGMENT.test("goto(`/t/en/sahih/juz/${n}`)")).toBe(true);
    expect(HAND_BUILT_RESERVED_SEGMENT.test('resolve("/hizb/44")')).toBe(true);
    expect(HAND_BUILT_RESERVED_SEGMENT.test("goto(`/azkar/${slug}`)")).toBe(true);
  });

  it("the reserved-segment guard ignores product pages and builder outputs", () => {
    expect(HAND_BUILT_RESERVED_SEGMENT.test('href="/settings"')).toBe(false);
    expect(HAND_BUILT_RESERVED_SEGMENT.test('href="/search"')).toBe(false);
    expect(HAND_BUILT_RESERVED_SEGMENT.test("href={publicHref(surahPathFor(ctx, slug))}")).toBe(false);
  });

  it("the nav-signal scope ignores non-navigation uses (seo path, comments)", () => {
    expect(handBuiltNavHits('<Seo path="/juz" />')).toEqual([]);
    expect(handBuiltNavHits("<Seo path={`/page/${n}`} />")).toEqual([]);
    expect(handBuiltNavHits('// href="/foo" was the old route')).toEqual([]);
    expect(handBuiltNavHits('/* <a href="/bar">legacy</a> */')).toEqual([]);
    expect(handBuiltNavHits('const url = "https://example.com/baz";')).toEqual([]);
  });
});

describe("translated range-route fixtures preserve active source context across navigation", () => {
  const ctx = surahRouteContext("ms.basmeih");
  const ARABIC = surahRouteContext("uthmani");

  it("routeContextFromParams keeps the translation segment for a translated range route", () => {
    expect(routeContextFromParams({ lang: "ms", translator: "basmeih", n: "30" })).toEqual({
      kind: "translation",
      lang: "ms",
      translator: "basmeih",
    });
    expect(routeContextFromParams({ n: "30" })).toEqual({ kind: "arabic" });
  });

  it("page navigation keeps /t/<lang>/<translator> via globalPagePathFor", () => {
    const prev = globalPagePathFor(ctx, 6);
    const next = globalPagePathFor(ctx, 8);
    expect(prev).toBe("/t/ms/basmeih/page/6");
    expect(next).toBe("/t/ms/basmeih/page/8");
    expect(prev.includes("/t/ms/basmeih/")).toBe(true);
    expect(next).not.toBe(globalPagePathFor(ARABIC, 8));
  });

  it("juz navigation keeps /t/<lang>/<translator> via juzPathFor (juz 30 on all paths)", () => {
    expect(juzPathFor(ctx, 30)).toBe("/t/ms/basmeih/juz/30");
    expect(juzPathFor(ARABIC, 30)).toBe("/juz/30");
    expect(juzPathFor(ctx, 30)).not.toBe(juzPathFor(ARABIC, 30));
    expect(juzPathFor(ctx, 30).includes("/t/ms/basmeih/")).toBe(true);
  });

  it("surah navigation from a range route keeps /t/<lang>/<translator> via surahPathFor", () => {
    const surahSlug = "ar-rum";
    expect(surahPathFor(ctx, surahSlug)).toBe("/ar-rum/t/ms/basmeih");
    expect(surahPathFor(ctx, surahSlug).includes("/t/ms/basmeih")).toBe(true);
    expect(surahPathFor(ctx, surahSlug)).not.toBe(surahPathFor(ARABIC, surahSlug));
  });

  it("ayah navigation from a range route keeps /t/<lang>/<translator> via surahAyahPathFor", () => {
    const surah = { slug: "ar-rum", num: 30 };
    const path = surahAyahPathFor(ctx, surah, 12);
    expect(path).toBe("/ar-rum/t/ms/basmeih#ayah-30-12");
    expect(path.includes("/t/ms/basmeih")).toBe(true);
    expect(path).not.toBe(surahAyahPathFor(ARABIC, surah, 12));
  });

  it("hizb navigation keeps /t/<lang>/<translator> via hizbPathFor", () => {
    expect(hizbPathFor(ctx, 60)).toBe("/t/ms/basmeih/hizb/60");
    expect(hizbPathFor(ARABIC, 1)).toBe("/hizb/1");
  });

  it("snippet navigation keeps /t/<lang>/<translator> via snippetPathFor", () => {
    const slug = "ayat-al-kursi";
    expect(snippetPathFor(ARABIC, slug)).toBe("/azkar/ayat-al-kursi");
    expect(snippetPathFor(ctx, slug)).toBe("/t/ms/basmeih/azkar/ayat-al-kursi");
    expect(snippetPathFor(ctx, slug).includes("/t/ms/basmeih/")).toBe(true);
    expect(snippetPathFor(ctx, slug)).not.toBe(snippetPathFor(ARABIC, slug));
  });

  it("snippet paths pass the canonical reader-href gate in both locales", () => {
    expect(readerHrefFor("en", snippetPathFor(ARABIC, "ayat-al-kursi"))).toBe("/azkar/ayat-al-kursi");
    expect(readerHrefFor("ar", snippetPathFor(ctx, "ayat-al-kursi"))).toBe("/ar/t/ms/basmeih/azkar/ayat-al-kursi");
  });

  it("translationIdFromSegments round-trips the active source id used by the reader", () => {
    if (ctx.kind !== "translation") throw new Error("expected translation ctx");
    const id = translationIdFromSegments(ctx.lang, ctx.translator);
    expect(id).toBe("ms.basmeih");
    expect(surahRouteContext(id)).toEqual(ctx);
  });
});
