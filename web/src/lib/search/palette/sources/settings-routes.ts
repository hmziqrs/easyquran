import type { Path } from "$app/types";

import { PaletteGroups } from "#lib/search/palette/groups.js";
import { byScore, scoreFields } from "#lib/search/palette/scoring.js";
import type { PaletteEntry, PaletteSource } from "#lib/search/palette/types.js";

const SOURCE_ID = "settings.routes";
const SETTINGS_PATH = "/settings";

function settingsHref(): Path {
  return SETTINGS_PATH;
}

export const settingsRoutesSource: PaletteSource = {
  id: SOURCE_ID,
  groups: [PaletteGroups.Site],
  limit: 2,

  entries({ parsed }) {
    const label = "Settings";
    const detail = "Storage, appearance, reading, privacy";
    const score = parsed.isEmpty
      ? 0
      : scoreFields([label, "storage", "appearance", "fonts", "theme", "privacy", "account"], parsed.text);
    if (!parsed.isEmpty && score === 0) return [];

    const target = settingsHref();
    const entries: PaletteEntry[] = [
      {
        id: `${SOURCE_ID}:settings`,
        sourceId: SOURCE_ID,
        groupId: PaletteGroups.Site.id,
        label,
        detail,
        icon: "gear",
        score,
        href: target,
        dedupeKey: `href:${target}`,
      },
    ];

    return byScore(entries);
  },
};
