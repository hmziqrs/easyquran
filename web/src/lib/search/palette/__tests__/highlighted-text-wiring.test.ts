import { describe, expect, it } from "vitest";

const sources = import.meta.glob<string>("../../../**/*.{svelte,ts}", {
  query: "?raw",
  import: "default",
  eager: true,
});

const basename = (path: string): string => path.split("/").pop() ?? path;

function requireSource(name: string): string {
  const entry = Object.entries(sources).find(([path]) => basename(path) === name);
  if (!entry) throw new Error(`${name} should exist`);
  return entry[1];
}

describe("HighlightedText renders translation previews", () => {
  it("GlobalSearchPalette imports it and gates it on the preview dir", () => {
    const palette = requireSource("GlobalSearchPalette.svelte");
    expect(palette).toMatch(
      /import\s+HighlightedText\s+from\s+["']#lib\/components\/text\/HighlightedText\.svelte["']/,
    );
    expect(palette).toMatch(/\{#if entry\.preview\?\.dir\}[\s\S]*?<HighlightedText/);
    expect(palette).toMatch(/\{:else if entry\.preview\}[\s\S]*?<HighlightedArabic/);
  });

  it("translation-text.ts stamps preview dir so LTR rows reach it", () => {
    expect(requireSource("translation-text.ts")).toContain("dir: scope.direction");
  });

  it("HighlightedText applies the stamped dir itself", () => {
    const source = requireSource("HighlightedText.svelte");
    expect(source).toContain("<span {dir}");
    expect(source).not.toContain(["font", "arabic"].join("-"));
  });

  it("stays out of the text barrel — palette-tree-only import keeps it lazy", () => {
    const barrel = Object.entries(sources).find(([path]) => path.endsWith("/text/index.ts"));
    if (!barrel) throw new Error("components/text/index.ts should exist");
    expect(barrel[1]).not.toContain("HighlightedText");
  });
});
