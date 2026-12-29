import { QURAN_DATA } from "#lib/server/quran-data.js";

import { pageRows } from "#src/routes/(application)/pages/page-rows.js";
import type { RequestHandler } from "./$types";

export const prerender = true;

export const GET: RequestHandler = () => Response.json(pageRows(QURAN_DATA));
