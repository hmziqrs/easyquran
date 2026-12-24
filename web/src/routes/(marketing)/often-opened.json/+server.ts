import { QURAN_DATA } from "#lib/server/quran-data.js";

import { oftenOpenedRows } from "../often-opened";
import type { RequestHandler } from "./$types";

export const prerender = true;

export const GET: RequestHandler = () => Response.json(oftenOpenedRows(QURAN_DATA));
