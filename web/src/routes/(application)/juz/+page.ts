import { publicHref } from "#lib/i18n/public-href.js";

import { loadIndexRows } from "#src/routes/(application)/surah/load-index-rows.js";
import type { PageLoad } from "./$types";
import { juzRows } from "./juz-rows";

export const prerender = true;

export const load: PageLoad = async ({ fetch }) => ({
  ajzur: await loadIndexRows(fetch, publicHref("/juz/rows.json"), juzRows),
});
