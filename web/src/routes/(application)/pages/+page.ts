import { publicHref } from "#lib/i18n/public-href.js";

import { loadIndexRows } from "../surah/load-index-rows";
import type { PageLoad } from "./$types";
import { pageRows } from "./page-rows";

export const prerender = true;

export const load: PageLoad = async ({ fetch }) => ({
  rows: await loadIndexRows(fetch, publicHref("/pages/rows.json"), pageRows),
});
