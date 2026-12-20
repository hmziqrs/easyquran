import { describe, expect, it } from "vitest";

const sources = import.meta.glob("../../../**/*.{svelte,ts}", {
  query: "?raw",
  import: "default",
  eager: true,
});

const PALETTE = "GlobalSearchPalette";
const basename = (path: string): string => path.split("/").pop() ?? path;

const referrers = Object.entries(sources).filter(
  ([path, src]) =>
    basename(path) !== "GlobalSearchPalette.svelte" && !path.includes("__tests__") && src.includes(PALETTE),
);

describe("global search palette stays out of the initial bundle", () => {
  it("is referenced only by the loader module", () => {
    expect(
      referrers.map(([path]) => path),
      "only palette-loader.ts may reference GlobalSearchPalette",
    ).toEqual([expect.stringContaining("palette-loader.ts")]);
  });

  it("is reached through a dynamic import, never a static one", () => {
    for (const [path, src] of referrers) {
      expect(src, `${path} must use import(), not a static import`).toMatch(
        /import\(\s*["'][^"']*GlobalSearchPalette\.svelte["']\s*\)/,
      );
      expect(src, `${path} must not statically import the palette`).not.toMatch(
        /^\s*import\s[^(]*GlobalSearchPalette/m,
      );
    }
  });

  it("keeps the always-mounted entry component free of heavy dependencies", () => {
    const entry = Object.entries(sources).find(([path]) => basename(path) === "GlobalSearch.svelte");
    expect(entry, "GlobalSearch.svelte should exist").toBeDefined();
    const imports = (entry?.[1].match(/^\s*import\s.*$/gm) ?? []).join("\n");
    for (const heavy of ["bits-ui", "#lib/search/palette/index.js", "#lib/quran/", "#lib/data/quran.js"]) {
      expect(imports, `GlobalSearch.svelte must not import ${heavy}`).not.toContain(heavy);
    }
  });
});
