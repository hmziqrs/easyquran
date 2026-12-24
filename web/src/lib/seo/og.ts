import { SITE } from "#lib/config/site.js";

export const STATIC_OG_SLUGS = [
  "about",
  "faq",
  "contact",
  "changelog",
  "privacy",
  "terms",
  "dmca",
  "daily-ayah",
  "surah",
  "juz",
  "pages",
  "azkar",
  "search",
  "bookmarks",
  "downloads",
  "yours",
] as const;

export type StaticOgSlug = (typeof STATIC_OG_SLUGS)[number];

const STATIC_OG_SLUG_SET: ReadonlySet<string> = new Set(STATIC_OG_SLUGS);

const SURAH_SLUGS: ReadonlySet<string> = new Set([
  "al-fatihah",
  "al-baqarah",
  "aal-i-imran",
  "an-nisa",
  "al-maidah",
  "al-anam",
  "al-araf",
  "al-anfal",
  "at-tawbah",
  "yunus",
  "hud",
  "yusuf",
  "ar-rad",
  "ibrahim",
  "al-hijr",
  "an-nahl",
  "al-isra",
  "al-kahf",
  "maryam",
  "taha",
  "al-anbiya",
  "al-hajj",
  "al-muminun",
  "an-nur",
  "al-furqan",
  "ash-shuara",
  "an-naml",
  "al-qasas",
  "al-ankabut",
  "ar-rum",
  "luqman",
  "as-sajdah",
  "al-ahzab",
  "saba",
  "fatir",
  "ya-sin",
  "as-saffat",
  "sad",
  "az-zumar",
  "ghafir",
  "fussilat",
  "ash-shura",
  "az-zukhruf",
  "ad-dukhan",
  "al-jathiyah",
  "al-ahqaf",
  "muhammad",
  "al-fath",
  "al-hujurat",
  "qaf",
  "adh-dhariyat",
  "at-tur",
  "an-najm",
  "al-qamar",
  "ar-rahman",
  "al-waqiah",
  "al-hadid",
  "al-mujadila",
  "al-hashr",
  "al-mumtahanah",
  "as-saff",
  "al-jumuah",
  "al-munafiqun",
  "at-taghabun",
  "at-talaq",
  "at-tahrim",
  "al-mulk",
  "al-qalam",
  "al-haqqah",
  "al-maarij",
  "nuh",
  "al-jinn",
  "al-muzzammil",
  "al-muddaththir",
  "al-qiyamah",
  "al-insan",
  "al-mursalat",
  "an-naba",
  "an-naziat",
  "abasa",
  "at-takwir",
  "al-infitar",
  "al-mutaffifin",
  "al-inshiqaq",
  "al-buruj",
  "at-tariq",
  "al-ala",
  "al-ghashiyah",
  "al-fajr",
  "al-balad",
  "ash-shams",
  "al-layl",
  "ad-duha",
  "ash-sharh",
  "at-tin",
  "al-alaq",
  "al-qadr",
  "al-bayyinah",
  "az-zalzalah",
  "al-adiyat",
  "al-qariah",
  "at-takathur",
  "al-asr",
  "al-humazah",
  "al-fil",
  "quraysh",
  "al-maun",
  "al-kawthar",
  "al-kafirun",
  "an-nasr",
  "al-masad",
  "al-ikhlas",
  "al-falaq",
  "an-nas",
]);

function normalizePathname(path: string): string {
  const withoutHashOrQuery = path.split(/[?#]/)[0] ?? "";
  const withLeadingSlash = withoutHashOrQuery.startsWith("/") ? withoutHashOrQuery : `/${withoutHashOrQuery}`;
  const withoutTrailingSlash = withLeadingSlash.replace(/\/+$/, "");
  if (withoutTrailingSlash === "/ar") return "";
  if (withoutTrailingSlash.startsWith("/ar/")) return withoutTrailingSlash.slice(3);
  return withoutTrailingSlash;
}

function ogSlugForSegments(segments: readonly string[]): string | null {
  const first = segments[0];
  if (!first) return null;
  if (segments.length === 1 && (STATIC_OG_SLUG_SET.has(first) || SURAH_SLUGS.has(first))) {
    return first;
  }
  if (first === "azkar") return "azkar";
  if (first === "juz") return "juz";
  if (first === "page") return "pages";
  if (SURAH_SLUGS.has(first)) return first;
  return null;
}

export function ogImageUrlForPath(path: string): string {
  const normalized = normalizePathname(path);
  if (normalized === "" || normalized === "/") return `${SITE.url}/og.png`;
  const slug = ogSlugForSegments(normalized.split("/").filter(Boolean));
  if (slug) return `${SITE.url}/og/${slug}.png`;
  return `${SITE.url}/og.png`;
}
