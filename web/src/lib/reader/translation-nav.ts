import { browser } from "$app/env";
import type { ReadonlyURL } from "$app/state";

import {
  globalPagePathFor,
  hizbPathFor,
  juzPathFor,
  snippetPathFor,
  surahPathFor,
  type SurahRouteContext,
} from "#lib/data/quran.js";
import { deLocalizeUrl } from "#lib/paraglide/runtime.js";

export type ReaderPosition =
  | { kind: "surah"; slug: string; lang?: string; translator?: string; v?: string }
  | { kind: "globalPage"; n: number; lang?: string; translator?: string }
  | { kind: "juz"; n: number; lang?: string; translator?: string }
  | { kind: "hizb"; n: number; lang?: string; translator?: string }
  | { kind: "snippet"; slug: string; lang?: string; translator?: string }
  | null;

export type TranslationTarget = { id: string; lang: string; translator: string };

function toNum(s: string | undefined): number {
  const n = s ? Number(s) : Number.NaN;
  return Number.isSafeInteger(n) && n > 0 ? n : 1;
}

const RESERVED_SINGLE_SEGMENTS = new Set([
  "app",
  "en",
  "juz",
  "page",
  "hizb",
  "rub",
  "t",
  "surah",
  "pages",
  "yours",
  "search",
  "settings",
  "bookmarks",
  "azkar",
]);

function arabicPositionOf(segs: readonly string[]): ReaderPosition {
  const head = segs[0];
  const second = segs[1];
  if (!head) return null;
  if (head === "page") return second ? { kind: "globalPage", n: toNum(second) } : null;
  if (head === "juz") return second ? { kind: "juz", n: toNum(second) } : null;
  if (head === "hizb") return second ? { kind: "hizb", n: toNum(second) } : null;
  if (head === "azkar") return second ? { kind: "snippet", slug: second } : null;
  if (RESERVED_SINGLE_SEGMENTS.has(head)) return null;
  return { kind: "surah", slug: head };
}

function translatedPositionOf(segs: readonly string[], tIdx: number): ReaderPosition {
  const lang = segs[tIdx + 1];
  const translator = segs[tIdx + 2];
  if (!lang || !translator) return null;
  if (tIdx === 1) {
    const slug = segs[0];
    return slug ? { kind: "surah", slug, lang, translator } : null;
  }
  const kind = segs[tIdx + 3];
  const arg = segs[tIdx + 4];
  if (!arg) return null;
  if (kind === "azkar") return { kind: "snippet", slug: arg, lang, translator };
  if (kind === "page") return { kind: "globalPage", n: toNum(arg), lang, translator };
  if (kind === "juz") return { kind: "juz", n: toNum(arg), lang, translator };
  if (kind === "hizb") return { kind: "hizb", n: toNum(arg), lang, translator };
  return null;
}

export function positionOf(pathname: string): ReaderPosition {
  const segs = pathname
    .replace(/^\/ar(?=\/)/, "")
    .replace(/^\//, "")
    .split("/")
    .filter(Boolean);
  if (segs.length === 0) return null;
  const tIdx = segs.indexOf("t");
  return tIdx === -1 ? arabicPositionOf(segs) : translatedPositionOf(segs, tIdx);
}

export function liveReaderPosition(fallbackUrl: URL | ReadonlyURL): ReaderPosition {
  if (browser) {
    const liveHref = window.location.href;
    const live = positionOf(deLocalizeUrl(liveHref).pathname);
    if (live !== null) return withVerseMirror(live, verseMirrorOf(liveHref));
  }
  const fallback = new URL(fallbackUrl.href);
  return withVerseMirror(positionOf(deLocalizeUrl(fallback).pathname), verseMirrorOf(fallback.href));
}

const VERSE_MIRROR = /^(\d+):(\d+)$/;
function verseMirrorOf(href: string): string | undefined {
  const v = new URL(href).searchParams.get("v") ?? "";
  return VERSE_MIRROR.test(v) ? v : undefined;
}

function withVerseMirror(pos: ReaderPosition, v: string | undefined): ReaderPosition {
  if (pos === null || pos.kind !== "surah" || v === undefined) return pos;
  return { ...pos, v };
}

export function arabicHrefFor(pos: ReaderPosition): `/${string}` | null {
  if (!pos) return null;
  const ctx: SurahRouteContext = { kind: "arabic" };
  if (pos.kind === "surah") return withMirrorSearch(surahPathFor(ctx, pos.slug), pos.v);
  if (pos.kind === "globalPage") return globalPagePathFor(ctx, pos.n);
  if (pos.kind === "juz") return juzPathFor(ctx, pos.n);
  if (pos.kind === "snippet") return snippetPathFor(ctx, pos.slug);
  return hizbPathFor(ctx, pos.n);
}

function ctxFor(target: TranslationTarget): SurahRouteContext {
  return { kind: "translation", lang: target.lang, translator: target.translator };
}

function withMirrorSearch(href: `/${string}`, v: string | undefined): `/${string}` {
  if (v === undefined) return href;
  return `${href}?v=${v}` as `/${string}`;
}

export function hrefFor(pos: ReaderPosition, target: TranslationTarget): `/${string}` | null {
  if (!pos) return null;
  const ctx = ctxFor(target);
  if (pos.kind === "surah") return withMirrorSearch(surahPathFor(ctx, pos.slug), pos.v);
  if (pos.kind === "globalPage") return globalPagePathFor(ctx, pos.n);
  if (pos.kind === "juz") return juzPathFor(ctx, pos.n);
  if (pos.kind === "snippet") return snippetPathFor(ctx, pos.slug);
  return hizbPathFor(ctx, pos.n);
}
