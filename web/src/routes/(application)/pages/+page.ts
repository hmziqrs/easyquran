import { publicHref } from "#lib/i18n/public-href.js";

import { loadIndexRows } from "#src/routes/(application)/surah/load-index-rows.js";
import type { PageLoad } from "./$types";
import { pageRows } from "./page-rows";

export const prerender = true;

export const load: PageLoad = async ({ fetch }) => ({
  rows: await loadIndexRows(fetch, publicHref("/pages/rows.json"), pageRows),
});
