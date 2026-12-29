import { QURAN_DATA } from "#lib/server/quran-data.js";

import { surahRows } from "#src/routes/(application)/surah/surah-rows.js";
import type { RequestHandler } from "./$types";

export const prerender = true;

export const GET: RequestHandler = () => Response.json(surahRows(QURAN_DATA));
