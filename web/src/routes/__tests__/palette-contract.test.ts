import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { describe, expect, it } from "vite-plus/test";

import { parseOklch } from "../../lib/theme/derive.ts";

// why: Vite's asset transform rewrites `new URL(literal, import.meta.url)` for .css targets into a non-file URL.
const css = readFileSync(resolve(process.cwd(), "src/routes/layout.css"), "utf8");

const CONTRACT_TOKENS = [
  "--background",
  "--background-subtle",
  "--surface",
  "--surface-raised",
  "--surface-hover",
  "--foreground",
  "--foreground-secondary",
  "--muted-foreground",
  "--border",
  "--border-strong",
  "--primary",
  "--primary-hover",
  "--primary-foreground",
  "--primary-soft",
  "--accent",
  "--accent-strong",
  "--accent-soft",
  "--success",
  "--warning",
  "--danger",
  "--focus-ring",
  "--reader-background",
  "--quran-foreground",
  "--translation-foreground",
  "--reader-divider",
] as const;

const PALETTES = ["sacred", "ink", "sepia", "sapphire"] as const;
const MODES = ["light", "dark"] as const;

const HUE_TOKENS = [
  "--hue-1",
  "--hue-1-soft",
  "--on-hue-1",
  "--hue-2",
  "--hue-2-soft",
  "--on-hue-2",
  "--hue-3",
  "--hue-3-soft",
  "--on-hue-3",
  "--hue-4",
  "--hue-4-soft",
  "--on-hue-4",
  "--hue-5",
  "--hue-5-soft",
  "--on-hue-5",
  "--hue-6",
  "--hue-6-soft",
  "--on-hue-6",
  "--hue-7",
  "--hue-7-soft",
  "--on-hue-7",
  "--hue-8",
  "--hue-8-soft",
  "--on-hue-8",
  "--hue-1-legible",
  "--hue-2-legible",
  "--hue-3-legible",
  "--hue-4-legible",
  "--hue-5-legible",
  "--hue-6-legible",
  "--hue-7-legible",
  "--hue-8-legible",
] as const;

const GROUND_TOKENS = [
  "--background",
  "--background-subtle",
  "--surface",
  "--surface-raised",
  "--surface-hover",
  "--foreground",
  "--foreground-secondary",
  "--muted-foreground",
  "--border",
  "--border-strong",
] as const;

function paletteBlock(palette: string, mode: string): string {
  const marker = `[data-palette="${palette}"][data-mode="${mode}"]`;
  const start = css.indexOf(marker);
  expect(start, `missing palette block ${marker}`).toBeGreaterThanOrEqual(0);
  const open = css.indexOf("{", start);
  const close = css.indexOf("\n}", open);
  return css.slice(open + 1, close);
}

function tokenValue(block: string, token: string): string | null {
  const m = new RegExp(`${token}:\\s*([^;]+);`).exec(block);
  return m ? m[1]!.trim() : null;
}

describe("layout.css palette contract", () => {
  for (const palette of PALETTES) {
    for (const mode of MODES) {
      it(`defines the full §4 contract for ${palette} ${mode}`, () => {
        const block = paletteBlock(palette, mode);
        for (const token of CONTRACT_TOKENS) {
          expect(block, `${palette} ${mode} missing ${token}`).toContain(`${token}:`);
        }
      });
    }
  }

  it("defines the additive hue set (plan 01) in all eight blocks", () => {
    for (const palette of PALETTES) {
      for (const mode of MODES) {
        const block = paletteBlock(palette, mode);
        for (const token of HUE_TOKENS) {
          expect(block, `${palette} ${mode} missing ${token}`).toContain(`${token}:`);
        }
      }
    }
  });

  it("shares one hue set across palettes within a mode (only the accent differs)", () => {
    for (const mode of MODES) {
      const sacredBlock = paletteBlock("sacred", mode);
      for (const token of HUE_TOKENS) {
        const expected = tokenValue(sacredBlock, token);
        expect(expected, `sacred ${mode} ${token} has no value`).not.toBeNull();
        for (const palette of PALETTES) {
          if (palette === "sacred") continue;
          expect(
            tokenValue(paletteBlock(palette, mode), token),
            `${palette} ${mode} ${token}`,
          ).toBe(expected);
        }
      }
    }
  });

  it("shares one neutral ground across palettes within a mode (plan 01)", () => {
    for (const mode of MODES) {
      const sacredBlock = paletteBlock("sacred", mode);
      for (const token of GROUND_TOKENS) {
        const expected = tokenValue(sacredBlock, token);
        expect(expected, `sacred ${mode} ${token} has no value`).not.toBeNull();
        for (const palette of PALETTES) {
          if (palette === "sacred") continue;
          expect(
            tokenValue(paletteBlock(palette, mode), token),
            `${palette} ${mode} ${token}`,
          ).toBe(expected);
        }
      }
    }
  });

  it("declares every light --background as zero-chroma oklch (no tint sneaks back in)", () => {
    for (const palette of PALETTES) {
      const raw = tokenValue(paletteBlock(palette, "light"), "--background");
      expect(raw, `${palette} light --background missing`).not.toBeNull();
      const ok = parseOklch(raw!);
      expect(ok, `${palette} light --background is not an oklch() value`).not.toBeNull();
      expect(ok!.c, `${palette} light --background chroma must be 0`).toBe(0);
    }
  });

  it("repoints the retired editorial accent onto the hue-2 family (plan 01)", () => {
    for (const palette of PALETTES) {
      for (const mode of MODES) {
        const block = paletteBlock(palette, mode);
        expect(block, `${palette} ${mode} --accent`).toContain("--accent: var(--hue-2);");
        expect(block, `${palette} ${mode} --accent-strong`).toContain(
          "--accent-strong: var(--hue-2);",
        );
        expect(block, `${palette} ${mode} --accent-soft`).toContain(
          "--accent-soft: var(--hue-2-soft);",
        );
      }
    }
  });

  it("zeroes both elevation tokens in both modes (boards have no shadows)", () => {
    const decls = [...css.matchAll(/--elev-(?:sm|md):\s*([^;]+);/g)];
    expect(decls.length, "expected four --elev-sm/md declarations").toBe(4);
    for (const [, value] of decls) {
      expect(value!.trim()).toBe("none");
    }
  });

  it("keys the dark variant off data-mode, not the retired data-theme", () => {
    expect(css).toContain('@custom-variant dark (&:where([data-mode="dark"]');
    expect(css).not.toContain('data-theme="dark"');
    expect(css).not.toContain("[data-surface=");
    expect(css).not.toContain("[data-accent=");
  });

  it("keeps the legacy alias shim below the palette blocks", () => {
    const aliasAt = css.indexOf("--bg: var(--background);");
    const lastPaletteAt = css.lastIndexOf('[data-palette="sapphire"][data-mode="dark"]');
    expect(aliasAt).toBeGreaterThan(lastPaletteAt);
  });

  it("aliases the legacy interactive accent to the primary family", () => {
    expect(css).toContain("--color-accent: var(--primary);");
    expect(css).toContain("--color-accent-fg: var(--accent-fg);");
    expect(css).toContain("--accent-fg: var(--primary-foreground);");
    expect(css).toContain("--color-pop: var(--accent);");
    expect(css).toContain("--color-ok: var(--success);");
    expect(css).toContain("--color-muted-foreground: var(--muted-foreground);");
  });

  it("keeps the border utility alive (border-border/divide-border consumers)", () => {
    expect(css).toContain("--color-border: var(--border);");
  });

  it("keeps muted text on --muted-foreground and --muted as the quiet surface", () => {
    expect(css).toContain("--color-muted-foreground: var(--muted-foreground);");
    expect(css).toContain("--muted: var(--surface-hover);");
  });
});
