import { error } from "@sveltejs/kit";

import { ogPngForSlug, ogSlugs } from "#lib/server/og.js";

import type { RequestHandler } from "./$types";

export const prerender = true;

export function entries() {
  return ogSlugs().map((slug) => ({ slug }));
}

const VALID_SLUGS = new Set(ogSlugs());

export const GET: RequestHandler = ({ params }) => {
  const slug = params.slug ?? "";
  if (!slug || !VALID_SLUGS.has(slug)) error(404, "Not found");
  return new Response(new Uint8Array(ogPngForSlug(slug)), {
    headers: {
      "content-type": "image/png",
      "cache-control": "public, max-age=86400, stale-while-revalidate=604800, stale-if-error=604800",
    },
  });
};
