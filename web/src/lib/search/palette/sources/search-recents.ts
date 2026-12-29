import { commandPalette } from "#lib/stores/command-palette.svelte.js";
import { searchRecents } from "#lib/stores/search-recents.svelte.js";

import { PaletteGroups } from "#lib/search/palette/groups.js";
import type { PaletteEntry, PaletteSource } from "#lib/search/palette/types.js";

const SOURCE_ID = "search.recents";
const RECENTS_LIMIT = 5;

export const searchRecentsSource: PaletteSource = {
  id: SOURCE_ID,
  groups: [PaletteGroups.RecentQueries],
  limit: RECENTS_LIMIT,

  enabled({ parsed }) {
    return parsed.isEmpty;
  },

  entries(): PaletteEntry[] {
    return searchRecents.queries.map((q) => ({
      id: `${SOURCE_ID}:${q}`,
      sourceId: SOURCE_ID,
      groupId: PaletteGroups.RecentQueries.id,
      label: q,
      icon: "history",
      score: 0,
      keepOpen: true,
      run: () => commandPalette.setQuery(q),
    }));
  },
};
