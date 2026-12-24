import type { AboutCounts } from "#lib/i18n/about-copy.js";
import { publicHref } from "#lib/i18n/public-href.js";

import type { PageLoad } from "./$types";

async function loadCounts(fetcher: (url: string) => Promise<Response>): Promise<AboutCounts> {
  try {
    const response = await fetcher(publicHref("/about/counts.json"));
    if (response.ok) return (await response.json()) as AboutCounts;
  } catch {}
  const { aboutCounts } = await import("./about-counts");
  return aboutCounts();
}

export const load: PageLoad = async ({ fetch }) => ({ counts: await loadCounts(fetch) });
