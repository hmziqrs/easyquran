import type { Path } from "$app/types";

import { PaletteGroups } from "#lib/search/palette/groups.js";
import { byScore, scoreFields } from "#lib/search/palette/scoring.js";
import type { PaletteEntry, PaletteSource } from "#lib/search/palette/types.js";

const SOURCE_ID = "search.routes";
const SEARCH_PATH = "/search";

function searchHref(): Path {
  return SEARCH_PATH;
}

export const searchRoutesSource: PaletteSource = {
  id: SOURCE_ID,
  groups: [PaletteGroups.Site],
  limit: 1,

  entries({ parsed }) {
    const label = "Search";
    const detail = "Full-text Arabic and translations";
    const score = parsed.isEmpty ? 0 : scoreFields([label, "find", "translations", "lookup", "quran"], parsed.text);
    if (!parsed.isEmpty && score === 0) return [];

    const target = searchHref();
    const entries: PaletteEntry[] = [
      {
        id: `${SOURCE_ID}:search`,
        sourceId: SOURCE_ID,
        groupId: PaletteGroups.Site.id,
        label,
        detail,
        icon: "search",
        score,
        href: target,
        dedupeKey: `href:${target}`,
      },
    ];

    return byScore(entries);
  },
};
