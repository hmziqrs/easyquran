import { ogPngForPath } from "#lib/server/og.js";

import type { RequestHandler } from "./$types";

export const prerender = true;

export const GET: RequestHandler = () =>
  new Response(new Uint8Array(ogPngForPath("/")), {
    headers: {
      "content-type": "image/png",
      "cache-control": "public, max-age=86400, stale-while-revalidate=604800, stale-if-error=604800",
    },
  });
