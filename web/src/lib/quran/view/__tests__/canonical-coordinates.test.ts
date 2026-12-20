import { describe, expect, it } from "vitest";

import type { QuranCoordinateRow } from "#lib/quran/sql.js";
import { isCanonicalAyahCoordinate, validateCanonicalCoordinates } from "#lib/quran/view/canonical-coordinates.js";
import { QURAN_DATA } from "#lib/server/quran-data.js";

const CANONICAL_QURAN_COORDINATES = QURAN_DATA.coordinates;

function canonicalRows(): QuranCoordinateRow[] {
  return CANONICAL_QURAN_COORDINATES.surahs.flatMap((surah) =>
    Array.from({ length: surah.ayahCount }, (_, index) => ({
      globalIndex: surah.startGlobal + index,
      surah: surah.surah,
      ayah: index + 1,
    })),
  );
}

describe("canonical source-coordinate validation", () => {
  it("accepts every immutable catalog coordinate", () => {
    const rows = canonicalRows();
    expect(rows).toHaveLength(6236);
    expect(() => validateCanonicalCoordinates("fixture", rows, CANONICAL_QURAN_COORDINATES)).not.toThrow();
  });

  it("validates individual wire coordinates against the same projection", () => {
    expect(isCanonicalAyahCoordinate(262, 2, 255, CANONICAL_QURAN_COORDINATES)).toBe(true);
    expect(isCanonicalAyahCoordinate(263, 2, 255, CANONICAL_QURAN_COORDINATES)).toBe(false);
    expect(isCanonicalAyahCoordinate(294, 2, 287, CANONICAL_QURAN_COORDINATES)).toBe(false);
  });

  it("fails closed on a shifted or duplicated source key", () => {
    const rows = canonicalRows();
    rows[7] = { ...must(rows[7]), ayah: 2 };
    expect(() => validateCanonicalCoordinates("fixture", rows, CANONICAL_QURAN_COORDINATES)).toThrow(
      "coordinate 8/2:2 != 8/2:1",
    );
  });
});

function must<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error("expected defined value");
  return value;
}
