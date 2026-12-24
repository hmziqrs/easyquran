import { readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";

import { describe, expect, it } from "vitest";

const css = readFileSync(resolve(process.cwd(), "src/routes/layout.css"), "utf8");
const pkg = readFileSync(resolve(process.cwd(), "package.json"), "utf8");

const MAX_WEIGHT = 600;

const CDN_PATTERN = new RegExp("fonts\\." + "(googleapis|gstatic)");

function tokenValue(name: string, suffix: string): string | undefined {
  const decl = suffix === "" ? `${name}\\s*:` : `${name}--${suffix}\\s*:`;
  const match = css.match(new RegExp(`^\\s*${decl}([^;]+);`, "mu"));
  return match?.[1]?.trim();
}

function textFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...textFiles(full));
    } else if (/\.(?:ts|js|mjs|svelte|css|json|html|xml|txt|webmanifest)$/u.test(entry.name)) {
      out.push(full);
    }
  }
  return out;
}

describe("fonts gate (plan 02)", () => {
  it("layout.css has no CDN font imports", () => {
    expect(css).not.toMatch(CDN_PATTERN);
    expect(css).not.toMatch(/@import\s+url\(\s*https?:/u);
  });

  it("no source or static file references the Google Fonts CDN", () => {
    const roots = ["src", "static"].map((r) => resolve(process.cwd(), r));
    const offenders = roots.flatMap((root) => textFiles(root).filter((f) => CDN_PATTERN.test(readFileSync(f, "utf8"))));
    expect(offenders).toEqual([]);
  });

  it("--font-sans resolves to the self-hosted Onest family", () => {
    const sans = tokenValue("--font-sans", "");
    expect(sans).toMatch(/^"Onest Variable"/u);
    expect(sans).not.toMatch(/Nunito|ui-rounded/u);
    expect(css).toMatch(/@import\s+"@fontsource-variable\/onest"/u);
  });

  it("--font-mono resolves to the self-hosted JetBrains Mono family", () => {
    const mono = tokenValue("--font-mono", "");
    expect(mono).toMatch(/^"JetBrains Mono Variable"/u);
    expect(css).toMatch(/@import\s+"@fontsource-variable\/jetbrains-mono"/u);
    expect(css).not.toMatch(/geist-mono/iu);
  });

  it("Inter and Newsreader are gone from layout.css and package.json", () => {
    for (const hay of [css, pkg]) {
      expect(hay).not.toMatch(/fontsource-variable\/inter/u);
      expect(hay).not.toMatch(/newsreader/iu);
      expect(hay).not.toMatch(/Inter Variable/u);
    }
    expect(pkg).toMatch(/@fontsource-variable\/onest/u);
  });

  it("--font-display is retired (no token, no consumer)", () => {
    expect(css).not.toMatch(/--font-display/u);
    expect(css).not.toMatch(/font-serif/u);
  });

  it("ramp tracking is encoded on the roles (plan 02 / boards)", () => {
    expect(tokenValue("--text-display-xl", "letter-spacing")).toBe("-0.04em");
    expect(tokenValue("--text-h1", "letter-spacing")).toBe("-0.035em");
    expect(tokenValue("--text-h2", "letter-spacing")).toBe("-0.03em");
    expect(tokenValue("--text-h3", "letter-spacing")).toBe("-0.025em");
    expect(tokenValue("--text-micro", "letter-spacing")).toBe("0");
  });

  it("no app source asks for a weight above 600 (bold/extrabold/black, 700–900)", () => {
    const heavy = /\bfont-(?:bold|extrabold|black)\b|font-weight:\s*[7-9]00\b/u;
    const offenders = textFiles(resolve(process.cwd(), "src"))
      .filter((f) => !f.includes("__tests__"))
      .filter((f) => heavy.test(readFileSync(f, "utf8")));
    expect(offenders).toEqual([]);
  });

  it("no declared weight in layout.css exceeds the brand kit ceiling", () => {
    const weights = [...css.matchAll(/font-weight:\s*(\d{3})\s*;/gu)].map((m) => Number(m[1]));
    expect(weights.length).toBeGreaterThan(0);
    expect(weights.filter((w) => w > MAX_WEIGHT)).toEqual([]);
  });

  it("Arabic optical ratio is encoded and consumed by the .arabic utility", () => {
    expect(tokenValue("--font-size-arabic-ratio", "")).toBe("1.45");
    expect(css).toMatch(/@utility\s+arabic\s*\{/u);
    expect(css).toMatch(/font-size:\s*calc\(var\(--font-size-arabic-ratio\)\s*\*\s*1em\)/u);
  });
});
