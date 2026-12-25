import { sitemapIndex } from "@hmziqrs/brand-core/i18n/routing";

import { SITE } from "#lib/config/site.js";

export const prerender = true;

export function GET() {
  return new Response(sitemapIndex(SITE), {
    headers: { "content-type": "application/xml; charset=utf-8" },
  });
}
