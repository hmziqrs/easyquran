export const prerender = true;

import { MARKETING_ROUTES } from "#lib/config/site-structure.js";
import { getLocale } from "#lib/paraglide/runtime.js";
import { htmlToMarkdown, mdToPlain, textVariantEntries, textVariantSource } from "#lib/seo/render.js";

function matchMarketingText(slug: string): boolean {
  if (slug === "") return false;
  const page = slug === "index" ? "/" : `/${slug}`;
  return (Object.values(MARKETING_ROUTES) as readonly string[]).includes(page);
}

import type { RequestHandler } from "./$types";

export const entries = textVariantEntries;

export const GET: RequestHandler = async ({ fetch, params }) => {
  if (params.slug === undefined || !matchMarketingText(params.slug)) {
    return new Response("Not found", {
      status: 404,
      headers: { "content-type": "text/plain; charset=utf-8" },
    });
  }
  const source = textVariantSource(params.slug, getLocale());
  const res = await fetch(source.path);
  const md = htmlToMarkdown(await res.text());
  return new Response(mdToPlain(md), {
    headers: {
      "content-type": "text/plain; charset=utf-8",
      "content-language": source.lang,
    },
  });
};
