import { publicHref } from "#lib/i18n/public-href.js";

import { loadIndexRows } from "#src/routes/(application)/surah/load-index-rows.js";
import type { PageLoad } from "./$types";
import { oftenOpenedRows } from "./often-opened";

export const load: PageLoad = async ({ fetch }) => ({
  oftenOpened: await loadIndexRows(fetch, publicHref("/often-opened.json"), oftenOpenedRows),
});
