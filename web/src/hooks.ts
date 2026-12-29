import type { Reroute } from "@sveltejs/kit/hooks";

import { MARKETING_ROUTES } from "#lib/config/site-structure.js";
import { deLocalizeUrl } from "#lib/paraglide/runtime.js";
import { isLocalizedTextVariant } from "#lib/seo/text-variant-route.js";

const MARKETING_PATHS: ReadonlySet<string> = new Set(Object.values(MARKETING_ROUTES));
const SURAH_SEGMENT = "[a-z][a-z0-9]*(?:-[a-z0-9]+)*";
const CONTENT_LANGUAGE_SEGMENT = "[a-z][a-z0-9]*(?:-[a-z0-9]+)*";
const TRANSLATOR_SEGMENT = "[a-z0-9]+(?:[._-][a-z0-9]+)*";
const NUMBER = "[1-9][0-9]*";
const RANGE_SEGMENT = "(?:page|juz|hizb)";
const SNIPPET_SEGMENT = SURAH_SEGMENT;
const READER_ROUTE_PATTERNS = [
  new RegExp("^/(?:juz|surah|pages)$", "u"),
  new RegExp(`^/${SURAH_SEGMENT}$`, "u"),
  new RegExp(`^/${RANGE_SEGMENT}/${NUMBER}$`, "u"),
  new RegExp(`^/azkar(?:/${SNIPPET_SEGMENT})?$`, "u"),
  new RegExp(`^/${SURAH_SEGMENT}/t/${CONTENT_LANGUAGE_SEGMENT}/${TRANSLATOR_SEGMENT}$`, "u"),
  new RegExp(`^/t/${CONTENT_LANGUAGE_SEGMENT}/${TRANSLATOR_SEGMENT}/azkar/${SNIPPET_SEGMENT}$`, "u"),
  new RegExp(`^/t/${CONTENT_LANGUAGE_SEGMENT}/${TRANSLATOR_SEGMENT}/${RANGE_SEGMENT}/${NUMBER}$`, "u"),
  new RegExp(`^/${SURAH_SEGMENT}\\.md$`, "u"),
  new RegExp(`^/${RANGE_SEGMENT}/${NUMBER}\\.md$`, "u"),
  new RegExp(`^/${SURAH_SEGMENT}/t/${CONTENT_LANGUAGE_SEGMENT}/${TRANSLATOR_SEGMENT}\\.md$`, "u"),
  new RegExp(`^/t/${CONTENT_LANGUAGE_SEGMENT}/${TRANSLATOR_SEGMENT}/${RANGE_SEGMENT}/${NUMBER}\\.md$`, "u"),
  new RegExp("^/(?:search|settings|downloads|bookmarks|yours)$", "u"),
  new RegExp("^/yours/cards/[^/]+$", "u"),
];

function isReaderRoute(pathname: string): boolean {
  return (
    pathname.length <= 256 &&
    !pathname.includes("%") &&
    !pathname.includes("//") &&
    !MARKETING_PATHS.has(pathname) &&
    READER_ROUTE_PATTERNS.some((pattern) => pattern.test(pathname))
  );
}

function localizedReaderTuple(rawPathname: string, candidatePathname: string): boolean {
  if (!rawPathname.startsWith("/ar/")) return false;
  const candidate = rawPathname.slice(3);
  return candidate === candidatePathname && isReaderRoute(candidate);
}

export const reroute: Reroute = ({ url }) => {
  const candidate = deLocalizeUrl(url);
  if (localizedReaderTuple(url.pathname, candidate.pathname)) return candidate.pathname;
  if (isLocalizedTextVariant(url.pathname, candidate.pathname)) return candidate.pathname;
  if ((url.pathname === "/ar" || url.pathname === "/ar/") && candidate.pathname === "/") {
    return "/";
  }
  return url.pathname;
};
