import { building } from "$app/env";

import { publicHref, type PublicHref } from "#lib/i18n/public-href.js";

import type { PageLoad } from "./$types";
import { loadIndexRows } from "./load-index-rows";
import { surahRows } from "./surah-rows";

export const prerender = true;

async function prerenderLinks(fetcher: (url: string) => Promise<Response>): Promise<PublicHref[]> {
  if (!building) return [];
  const response = await fetcher(publicHref("/surah/prerender-links.json"));
  if (!response.ok) throw new Error(`[surah index] prerender links returned ${response.status}`);
  return (await response.json()) as PublicHref[];
}

export const load: PageLoad = async ({ fetch }) => ({
  surahs: await loadIndexRows(fetch, publicHref("/surah/rows.json"), surahRows),
  readerPrerenderHrefs: await prerenderLinks(fetch),
});
