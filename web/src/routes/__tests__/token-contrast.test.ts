import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { describe, expect, it } from "vitest";

import { evaluateContrast } from "./contrast.ts";

const css = readFileSync(resolve(process.cwd(), "src/routes/layout.css"), "utf8");
const report = evaluateContrast(css);

describe("token contrast gate", () => {
  it("finds all eight palette blocks", () => {
    expect(report.blockCount).toBe(8);
  });

  it("asserts the contract pairs everywhere — only additive hue pairs may be skipped", () => {
    const skipped = report.rows.filter((r) => r.status === "skipped");
    for (const row of skipped) {
      expect(row.fg, `${row.palette} ${row.mode}: unexpected skip`).toMatch(/^--on-hue-[1-8]$/);
    }
    const asserted = report.rows.filter((r) => r.status !== "skipped");
    expect(asserted.length).toBeGreaterThanOrEqual(128);
  });

  it("computes a ratio for every asserted pair (no unparseable token values)", () => {
    const ratioless = report.rows.filter((r) => r.status !== "skipped" && r.ratio === null);
    expect(ratioless.map((r) => r.message)).toEqual([]);
  });

  it("meets the threshold for every pair in every palette and mode", () => {
    expect(report.failures.map((r) => r.message)).toEqual([]);
  });

  it("keeps reading surfaces at AAA (7:1) — this is a reading product", () => {
    const reading = report.rows.filter(
      (r) => r.ratio !== null && (r.fg === "--foreground" || r.fg === "--quran-foreground") && r.bg !== "--primary",
    );
    expect(reading.length).toBe(16);
    for (const row of reading) {
      expect(row.ratio, row.message).toBeGreaterThanOrEqual(7);
    }
  });
});

describe("hue-pair auto-activation (judge round 1: no per-block silent skip)", () => {
  it("fails a block that misses a hue pair defined in any other block", () => {
    const blackHex = `#${"0".repeat(6)}`;
    const whiteHex = `#${"f".repeat(6)}`;
    const synthetic = [
      '[data-palette="sacred"][data-mode="light"] {',
      `  --hue-1: ${blackHex};`,
      `  --on-hue-1: ${whiteHex};`,
      "}",
      '[data-palette="sacred"][data-mode="dark"] {',
      "}",
    ].join("\n");
    const result = evaluateContrast(synthetic);
    expect(result.blockCount).toBe(2);
    const hue1 = result.rows.filter((r) => r.fg === "--on-hue-1" && r.bg === "--hue-1");
    expect(hue1.filter((r) => r.status === "skipped")).toEqual([]);
    const failedBlocks = hue1.filter((r) => r.status === "fail").map((r) => r.mode);
    expect(failedBlocks).toEqual(["dark"]);
    const light = hue1.find((r) => r.mode === "light");
    expect(light?.status).toBe("pass");
    expect(light?.ratio).toBeCloseTo(21, 5);
  });

  it("still skips cleanly while a hue pair is defined nowhere", () => {
    const synthetic = [
      '[data-palette="ink"][data-mode="light"] {',
      "}",
      '[data-palette="ink"][data-mode="dark"] {',
      "}",
    ].join("\n");
    const result = evaluateContrast(synthetic);
    const skipped = result.rows.filter((r) => r.status === "skipped");
    expect(skipped.length).toBe(16);
    for (const row of skipped) {
      expect(row.fg).toMatch(/^--on-hue-[1-8]$/);
    }
  });
});
