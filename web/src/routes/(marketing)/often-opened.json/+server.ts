import { QURAN_DATA } from "#lib/server/quran-data.js";

import { oftenOpenedRows } from "#src/routes/(marketing)/often-opened.js";
import type { RequestHandler } from "./$types";

export const prerender = true;

export const GET: RequestHandler = () => Response.json(oftenOpenedRows(QURAN_DATA));
