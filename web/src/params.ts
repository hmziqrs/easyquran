import { defineParams } from "@sveltejs/kit/params";

import { MARKETING_ROUTES } from "#lib/config/site-structure.js";

export function matchMarketingText(value: string): string | undefined {
  if (value === "") return undefined;
  const page = value === "index" ? "/" : `/${value}`;
  const known = (Object.values(MARKETING_ROUTES) as readonly string[]).includes(page);
  return known ? value : undefined;
}

const REJECT = new Set([
  "juz",
  "page",
  "hizb",
  "rub",
  "t",
  "surah",
  "pages",
  "yours",
  "azkar",
  "search",
  "settings",
  "bookmarks",
  "index",
  "about",
  "faq",
  "contact",
  "changelog",
  "privacy",
  "terms",
  "dmca",
]);
const SURAH_SEGMENT = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;

export function matchSurahSlug(value: string): string | undefined {
  if (!SURAH_SEGMENT.test(value) || REJECT.has(value)) return undefined;
  return value;
}

export const params = defineParams({
  marketingText: matchMarketingText,
  surahSlug: matchSurahSlug,
});
