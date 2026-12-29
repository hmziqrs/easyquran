import type { Path } from "$app/types";

import { authState } from "#lib/auth/auth-state.svelte.js";
import type { IconName } from "#lib/components/icon/icons.js";
import { MARKETING_PAGES, type MarketingPageId } from "#lib/config/site-structure.js";
import { baseEnglishPageCopy } from "#lib/i18n/base-english-copy.js";

import { PaletteGroups } from "#lib/search/palette/groups.js";
import { byScore, scoreFields } from "#lib/search/palette/scoring.js";
import type { PaletteEntry, PaletteSource } from "#lib/search/palette/types.js";

const SOURCE_ID = "site.routes";

export interface SiteRoute {
  href: Path;
  label: string;
  icon: IconName;
  keywords?: readonly string[];
}

const PAGE_ICONS: Record<MarketingPageId, IconName> = {
  home: "home",
  about: "info",
  faq: "question",
  contact: "mail",
  changelog: "history",
  privacy: "shield",
  terms: "page",
  dmca: "page",
};

const STATIC_ROUTES: readonly SiteRoute[] = [
  {
    href: "/surah",
    label: "Read the Quran",
    icon: "book",
    keywords: ["reader", "read", "mushaf", "quran", "open app"],
  },
  ...MARKETING_PAGES.map((page) => ({
    href: page.href as Path,
    label: baseEnglishPageCopy(page.id).label,
    icon: PAGE_ICONS[page.id],
    keywords: [page.id],
  })),
];

const accountRoute = (): SiteRoute =>
  authState.authenticated
    ? { href: "/account", label: "Account", icon: "user", keywords: ["profile", "settings"] }
    : {
        href: "/login",
        label: "Sign in",
        icon: "user",
        keywords: ["login", "sign up", "account"],
      };

export const siteRoutesSource: PaletteSource = {
  id: SOURCE_ID,
  groups: [PaletteGroups.Site],
  limit: 6,

  entries({ parsed }) {
    const routes = [...STATIC_ROUTES, accountRoute()];
    const entries: PaletteEntry[] = [];

    for (const route of routes) {
      const score = parsed.isEmpty ? 0 : scoreFields([route.label, route.href, ...(route.keywords ?? [])], parsed.text);
      if (!parsed.isEmpty && score === 0) continue;
      entries.push({
        id: `${SOURCE_ID}:${route.href}`,
        sourceId: SOURCE_ID,
        groupId: PaletteGroups.Site.id,
        label: route.label,
        icon: route.icon,
        score,
        href: route.href,
        dedupeKey: `href:${route.href}`,
      });
    }

    return byScore(entries);
  },
};
