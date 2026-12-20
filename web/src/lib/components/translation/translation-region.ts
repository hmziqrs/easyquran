import { uniq } from "es-toolkit";

import { REGION_LANGUAGES } from "./region-languages";
import { COUNTRY_TIMEZONES } from "./region-timezones";

let zoneCountry: Map<string, string> | null = null;

export function countryFromTimeZone(timeZone: string | undefined): string | null {
  if (timeZone === undefined || timeZone === "") return null;
  if (zoneCountry === null) {
    zoneCountry = new Map();
    for (const [country, zones] of Object.entries(COUNTRY_TIMEZONES)) {
      for (const zone of zones.split(" ")) zoneCountry.set(zone, country);
    }
  }
  return zoneCountry.get(timeZone) ?? null;
}

function regionOf(tag: string): string | null {
  try {
    const region = new Intl.Locale(tag).region;
    if (region !== undefined && /^[A-Z]{2}$/.test(region)) return region;
    return null;
  } catch {
    return null;
  }
}

export function regionsFromLanguageTags(tags: readonly string[]): string[] {
  return uniq(tags.map((tag) => regionOf(tag)).filter((region): region is string => region !== null));
}

export function baseLanguageCodes(tags: readonly string[]): string[] {
  return uniq(tags.map((tag) => (tag.split("-")[0] ?? "").toLowerCase()).filter((code) => code !== ""));
}

function currentTimeZone(): string | undefined {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone;
  } catch {
    return undefined;
  }
}

export function detectCountries(): string[] {
  const fromZone = countryFromTimeZone(currentTimeZone());
  return uniq([...(fromZone === null ? [] : [fromZone]), ...regionsFromLanguageTags(navigator.languages)]);
}

export function languagePriority(browserTags: readonly string[], countries: readonly string[]): string[] {
  const browser = baseLanguageCodes(browserTags);
  return uniq([
    ...browser.slice(0, 1),
    "en",
    ...browser.slice(1),
    ...countries.flatMap((country) => REGION_LANGUAGES[country] ?? []),
    "ar",
  ]);
}
