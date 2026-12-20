import raw from "./surah-names.json";

export interface SurahNamesSource {
  readonly source: string;
  readonly sourceUrl: string;
  readonly retrieved: string;
  readonly license: string;
}

function fail(message: string): never {
  throw new Error(`[surah-names] ${message}`);
}

function nonEmptyString(value: unknown, label: string): string {
  if (typeof value !== "string" || value === "") fail(`${label} must be a non-empty string`);
  return value;
}

const NAMES = raw.names;
if (!Array.isArray(NAMES) || NAMES.length !== 114) {
  fail(`expected 114 names, got ${Array.isArray(NAMES) ? NAMES.length : 0}`);
}

export const SURAH_NAMES_SOURCE: SurahNamesSource = Object.freeze({
  source: nonEmptyString(raw.source, "source"),
  sourceUrl: nonEmptyString(raw.sourceUrl, "sourceUrl"),
  retrieved: nonEmptyString(raw.retrieved, "retrieved"),
  license: nonEmptyString(raw.license, "license"),
});

export const SURAH_NAMES_ARABIC: readonly string[] = Object.freeze(
  NAMES.map((name, index) => nonEmptyString(name, `name ${index + 1}`)),
);
