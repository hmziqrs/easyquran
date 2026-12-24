import { readerPrerenderHrefs } from "#lib/components/i18n/reader-prerender.server.js";
import { SUPPORTED_UI_LOCALES } from "#lib/i18n/locales.js";
import { readerHrefFor } from "#lib/i18n/reader.js";
import { readerEntryPath } from "#lib/i18n/seo.js";
import { QURAN_DATA } from "#lib/server/quran-data.js";

import type { RequestHandler } from "./$types";

export const prerender = true;

export const GET: RequestHandler = () =>
  Response.json(readerPrerenderHrefs(QURAN_DATA, SUPPORTED_UI_LOCALES, readerHrefFor, readerEntryPath));
