import { error } from "@sveltejs/kit";

import { SNIPPETS, snippetForSlug, type SnippetKind, type SnippetRef } from "#lib/data/snippets.js";
import { stripTajweedMarkup } from "#lib/quran/view/tajweed.js";
import { QURAN_DATA } from "#lib/server/quran-data.js";
import { readRangeText } from "#lib/server/quran-sqlite.js";

import type { PageServerLoad } from "./$types";

export const prerender = true;

export function entries() {
  return SNIPPETS.map((snippet) => ({ slug: snippet.slug }));
}

export interface SnippetAyahRow {
  key: string;
  ayah: number;
  text: string;
}

export interface SnippetRefGroup {
  surah: number;
  slug: string;
  name: string;
  arabicName: string;
  ayahStart: number;
  ayahEnd: number;
  ayahs: SnippetAyahRow[];
}

export interface SnippetPageData {
  slug: string;
  kind: SnippetKind;
  title: { en: string; ar: string };
  description: { en: string; ar: string };
  refs: SnippetRefGroup[];
}

function refGroup(ref: SnippetRef): SnippetRefGroup {
  const surah = QURAN_DATA.surahByNum(ref.surah);
  const start = QURAN_DATA.globalIndexOf(ref.surah, ref.ayahStart);
  const end = QURAN_DATA.globalIndexOf(ref.surah, ref.ayahEnd);
  if (!surah || start === undefined || end === undefined || end < start) {
    error(500, `Invalid snippet ref: ${ref.surah}:${ref.ayahStart}-${ref.ayahEnd}`);
  }
  const { ayahs } = readRangeText(start, end);
  return {
    surah: surah.num,
    slug: surah.slug,
    name: surah.name,
    arabicName: surah.arabic,
    ayahStart: ref.ayahStart,
    ayahEnd: ref.ayahEnd,
    ayahs: ayahs.map((ayah) => ({
      key: ayah.key,
      ayah: ayah.ayah,
      text: stripTajweedMarkup(ayah.text),
    })),
  };
}

export const load: PageServerLoad = ({ params }) => {
  const snippet = snippetForSlug(params.slug);
  if (!snippet) error(404, `Unknown snippet: ${params.slug}`);
  const data: SnippetPageData = {
    slug: snippet.slug,
    kind: snippet.kind,
    title: snippet.title,
    description: snippet.description,
    refs: snippet.refs.map((ref) => refGroup(ref)),
  };
  return data;
};
