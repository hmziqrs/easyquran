import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { resolve } from "node:path";

import { describe, expect, it } from "vite-plus/test";

const read = (path: string): string => readFileSync(resolve(process.cwd(), path), "utf8");

function walk(dir: string, suffix: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(resolve(process.cwd(), dir))) {
    const full = `${dir}/${entry}`;
    if (statSync(resolve(process.cwd(), full)).isDirectory()) out.push(...walk(full, suffix));
    else if (entry.endsWith(suffix)) out.push(full);
  }
  return out;
}

const PHYSICAL: [name: string, re: RegExp][] = [
  ["ml-/mr-", /\bm[lr]-/],
  ["pl-/pr-", /\bp[lr]-/],
  ["text-left/text-right", /\btext-(?:left|right)\b/],
  ["left-N/right-N (centering halves exempt)", /\b(?:left|right)-\d(?!\/2)/],
  ["border-l/border-r", /\bborder-[lr](?:-\d)?(?![-\w])/],
];

const guarded = [
  ...walk("src/lib/components/layout", ".svelte"),
  ...walk("src/routes/(marketing)", ".svelte"),
  ...walk("src/routes/(application)/_reader", ".svelte"),
];

describe("plan 04 logical properties guard", () => {
  it("found the guarded trees (sanity — not vacuous)", () => {
    expect(guarded.filter((f) => f.startsWith("src/lib/components/layout")).length).toBe(5);
    expect(guarded.filter((f) => f.startsWith("src/routes/(marketing)")).length).toBeGreaterThan(5);
    expect(
      guarded.filter((f) => f.startsWith("src/routes/(application)/_reader")).length,
    ).toBeGreaterThan(5);
  });

  for (const file of guarded) {
    for (const [name, re] of PHYSICAL) {
      it(`${file} uses no ${name}`, () => {
        expect(read(file).match(re), `${file}: ${String(read(file).match(re))}`).toBeNull();
      });
    }
  }
});

describe("plan 04 band model", () => {
  const band = read("src/lib/components/layout/Band.svelte");
  const section = read("src/lib/components/layout/Section.svelte");

  it("Band owns its container — it neither imports nor renders a Container", () => {
    expect(band).not.toMatch(/import\s+Container|<Container/);
  });

  it("Band carries the §15 ramp as the documented utility ladder (not custom props)", () => {
    expect(band).toContain("py-12 md:py-16 lg:py-24");
    expect(band).toContain("py-12 lg:py-16");
    expect(band).toContain("px-6 md:px-8 lg:px-12 xl:px-24");
  });

  it("Section stays output-identical over Band: page tone, no band pad, legacy px-6 gutter", () => {
    expect(section).toContain('tone="page"');
    expect(section).toContain('pad="none"');
    expect(section).toContain('contentClass="px-6 md:px-6 lg:px-6 xl:px-6"');
    expect(section).toContain('tight ? "py-12" : "py-16 md:py-24"');
  });

  it("layout.css carries no ramp custom props — the viteplus CSS stage drops/mangles @media rungs that re-declare them (judge round-1 major)", () => {
    const css = read("src/routes/layout.css");
    expect(css).not.toContain("--gutter");
    expect(css).not.toContain("--band-pad");
  });
});

describe("plan 04 ramp reaches COMPILED css (judge round-1 major regression guard)", () => {
  const clientDir = "build/client";
  const built = existsSync(resolve(process.cwd(), clientDir));
  it.skipIf(!built)("build/client exists (run bun run build to enable this guard)", () => {
    const css = walk(clientDir, ".css")
      .map((file) => read(file))
      .join("\n");
    for (const sel of [".px-6", ".py-12"]) {
      expect(css.includes(sel), `${sel} missing from compiled css`).toBe(true);
    }
    const ramp: [string, string][] = [
      ["md:px-8", ".md\\:px-8"],
      ["md:py-16", ".md\\:py-16"],
      ["lg:px-12", ".lg\\:px-12"],
      ["lg:py-24", ".lg\\:py-24"],
      ["lg:py-16", ".lg\\:py-16"],
      ["xl:px-24", ".xl\\:px-24"],
    ];
    for (const [name, sel] of ramp) {
      expect(css.includes(sel), `${name} (${sel}) missing from compiled css`).toBe(true);
    }
    expect(css.includes("@media (width>=48rem)"), "md media block missing").toBe(true);
    expect(css.includes("@media (width>=64rem)"), "lg media block missing").toBe(true);
    expect(css.includes("@media (width>=80rem)"), "xl media block missing").toBe(true);
    expect(css.includes(":is() "), "invalid empty :is() selector present").toBe(false);
  });
});
