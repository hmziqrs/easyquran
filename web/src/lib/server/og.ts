import { createRequire } from "node:module";
import { dirname, join } from "node:path";

import { color, readTheme, svgPaint } from "@hmziqrs/brand-core/color";
import { ogCardFor, renderOgPng, type OgCtx, type OgEntryLike } from "@hmziqrs/brand-core/og";
import { Resvg } from "@resvg/resvg-js";

import openPagesSvg from "#lib/assets/open-pages.svg?raw";
import { BRAND_SITE } from "#lib/config/brand-site.js";
import { SITE } from "#lib/config/site.js";
import { baseEnglishPageCopy } from "#lib/i18n/base-english-copy.js";
import { STATIC_OG_SLUGS, type StaticOgSlug } from "#lib/seo/og.js";
import { QURAN_DATA } from "#lib/server/quran-data.js";

import layoutCss from "../../routes/layout.css?raw";
import paletteCss from "@hmziqrs/brand-core/palette.css?raw";
import systemCss from "@hmziqrs/brand-core/system.css?raw";

const PRIMARY_TOKEN = /--primary:\s*([^;]+);/;
const OPEN_PAGES_PATH = openPagesSvg.match(/<path\b[^>]*\/>/u)?.[0]?.replace(/\s+id="[^"]*"/u, "") ?? "";
const MARK_GROUP_RE = /<g transform="translate\(1096 526\)">[\s\S]*?<\/g>/u;

const fontDir = dirname(
  createRequire(import.meta.url).resolve("@hmziqrs/brand-core/assets/fonts/onest-latin-400-normal.ttf"),
);
const fontFiles = ["onest-latin-400-normal.ttf", "onest-latin-500-normal.ttf", "onest-latin-600-normal.ttf"].map(
  (name) => join(fontDir, name),
);

const OG_SITE = {
  ...BRAND_SITE,
  wordmark: "easyquran",
  maker: false as const,
  description: baseEnglishPageCopy("home").description,
};

const HOME_ENTRY: OgEntryLike = {
  title: SITE.name,
  description: baseEnglishPageCopy("home").description,
  path: "/",
};

function marketingEntry(id: "about" | "faq" | "contact" | "changelog" | "privacy" | "terms" | "dmca"): OgEntryLike {
  const copy = baseEnglishPageCopy(id);
  return {
    title: copy.label,
    description: copy.description,
    path: `/${id}`,
  };
}

const STATIC_OG_ENTRIES: Readonly<Record<StaticOgSlug, OgEntryLike>> = {
  about: marketingEntry("about"),
  faq: marketingEntry("faq"),
  contact: marketingEntry("contact"),
  changelog: marketingEntry("changelog"),
  privacy: marketingEntry("privacy"),
  terms: marketingEntry("terms"),
  dmca: marketingEntry("dmca"),
  "daily-ayah": {
    title: "Daily Ayah",
    description: "One verse a day, delivered quietly.",
    path: "/daily-ayah",
  },
  surah: {
    title: "Surahs",
    description: "All 114 surahs of the Quran in mushaf or revelation order.",
    path: "/surah",
  },
  juz: {
    title: "Juz",
    description: "Browse all 30 juz of the Quran with verse boundaries and quick reading links.",
    path: "/juz",
  },
  pages: {
    title: "Pages",
    description: "Read the Quran across all 604 standard mushaf pages.",
    path: "/pages",
  },
  azkar: {
    title: "Azkar",
    description: "Curated Quranic verses and daily remembrances ready to read anytime.",
    path: "/azkar",
  },
  search: {
    title: "Search",
    description: "Search surahs, verses, and translations across the Quran.",
    path: "/search",
  },
  bookmarks: {
    title: "Bookmarks",
    description: "Your saved verses and reading spots, kept private on your device or synced.",
    path: "/bookmarks",
  },
  downloads: {
    title: "Downloads",
    description: "Save Quran scripts and translations for fast offline reading.",
    path: "/downloads",
  },
  yours: {
    title: "Yours",
    description: "Your reading history, bookmarks, and personal study space.",
    path: "/yours",
  },
};

function buildEntriesMap(): ReadonlyMap<string, OgEntryLike> {
  const entries = new Map<string, OgEntryLike>();
  for (const slug of STATIC_OG_SLUGS) {
    entries.set(slug, STATIC_OG_ENTRIES[slug]);
  }
  for (const surah of QURAN_DATA.surahs) {
    const place = surah.place === "meccan" ? "Meccan" : "Medinan";
    entries.set(surah.slug, {
      title: `Surah ${surah.name}`,
      description: `Surah ${surah.num} · ${surah.ayahCount} verses · ${place} · ${surah.meaning}`,
      path: `/${surah.slug}`,
    });
  }
  return entries;
}

const OG_ENTRIES = buildEntriesMap();

function buildDarkTheme(): Record<string, string> {
  const theme = readTheme(`${paletteCss}\n${systemCss}`).dark;
  const primary = PRIMARY_TOKEN.exec(layoutCss)?.[1]?.trim();
  if (primary) {
    return { ...theme, "--brand": primary };
  }
  return theme;
}

const DARK_THEME = buildDarkTheme();

function buildOpenPagesMark(theme: Record<string, string>): string {
  const tilePaint = svgPaint(color(theme, "brand"));
  const iconPaint = svgPaint(color(theme, "foreground"));
  const size = 60;
  const radius = 13.125;
  const inset = 3.75;
  const scale = (size - inset * 2) / 64;
  return (
    `<g transform="translate(1096 526)">` +
    `<rect width="${size}" height="${size}" rx="${radius}" ${tilePaint}/>` +
    `<g ${iconPaint} transform="translate(${inset} ${inset}) scale(${scale})">${OPEN_PAGES_PATH}</g>` +
    `</g>`
  );
}

const OPEN_PAGES_MARK = buildOpenPagesMark(DARK_THEME);

class BrandResvg extends Resvg {
  constructor(svg: string | Buffer, options?: ConstructorParameters<typeof Resvg>[1]) {
    const source = typeof svg === "string" ? svg : svg.toString("utf8");
    const next = source.includes('transform="translate(1096 526)"')
      ? source.replace(MARK_GROUP_RE, OPEN_PAGES_MARK)
      : source;
    super(next, options);
  }
}

function ogCtx(): OgCtx {
  return { Resvg: BrandResvg, fontFiles, color, svgPaint };
}

function normalizeSlug(pathname: string): string {
  const withoutHashOrQuery = pathname.split(/[?#]/)[0] ?? "";
  const cleaned = withoutHashOrQuery.replace(/^\/+|\/+$/g, "");
  if (cleaned === "ar") return "";
  if (cleaned.startsWith("ar/")) return cleaned.slice(3);
  return cleaned;
}

export function ogSlugs(): string[] {
  return [...OG_ENTRIES.keys()];
}

export function ogPngForPath(pathname?: string | null): Buffer {
  const slug = pathname ? normalizeSlug(pathname) : "";
  const entry = slug
    ? (OG_ENTRIES.get(slug) ?? { title: SITE.name, description: HOME_ENTRY.description, path: `/${slug}` })
    : HOME_ENTRY;
  const card = ogCardFor(entry, OG_SITE);
  return renderOgPng(ogCtx(), DARK_THEME, OG_SITE, card);
}

export function ogPngForSlug(slug: string): Buffer {
  return ogPngForPath(`/${slug}`);
}
