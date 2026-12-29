import { QURAN_DATA } from "#lib/server/quran-data.js";

import { juzRows } from "#src/routes/(application)/juz/juz-rows.js";
import type { RequestHandler } from "./$types";

export const prerender = true;

export const GET: RequestHandler = () => Response.json(juzRows(QURAN_DATA));
