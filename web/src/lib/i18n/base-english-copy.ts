import { MARKETING_PAGES, type MarketingPageId } from "#lib/config/site-structure.js";

export type BaseEnglishPageId = MarketingPageId;

export interface BaseEnglishPageCopy {
  readonly label: string;
  readonly title: string;
  readonly description: string;
}

export function baseEnglishPageCopy(pageId: BaseEnglishPageId): BaseEnglishPageCopy {
  switch (pageId) {
    case "home":
      return {
        label: "Home",
        title: "EasyQuran · the Quran, made easy to read",
        description: "Read the Quran. Free, no ads, and fast — nothing in the way of the text.",
      };
    case "about":
      return {
        label: "About",
        title: "About · EasyQuran",
        description: "What EasyQuran is, who it's for, and how it's built.",
      };
    case "faq":
      return {
        label: "FAQ",
        title: "FAQ · EasyQuran",
        description: "Questions about EasyQuran, answered plainly.",
      };
    case "contact":
      return {
        label: "Contact",
        title: "Contact · EasyQuran",
        description: "Get in touch — bug reports, script corrections and feature ideas.",
      };
    case "changelog":
      return {
        label: "Changelog",
        title: "Changelog · EasyQuran",
        description: "What changed in each release of EasyQuran.",
      };
    case "privacy":
      return {
        label: "Privacy",
        title: "Privacy · EasyQuran",
        description: "What EasyQuran collects, what it doesn't, and why.",
      };
    case "terms":
      return {
        label: "Terms",
        title: "Terms · EasyQuran",
        description: "The terms under which EasyQuran is provided.",
      };
    case "dmca":
      return {
        label: "DMCA",
        title: "DMCA · EasyQuran",
        description: "How to request removal of a source or submit a copyright takedown notice.",
      };
    default: {
      const unreachable: never = pageId;
      throw new Error(`Unhandled page id: ${String(unreachable)}`);
    }
  }
}

export function baseEnglishPageCopyForPath(path: string): BaseEnglishPageCopy | null {
  const page = MARKETING_PAGES.find((candidate) => candidate.href === path);
  if (page) return baseEnglishPageCopy(page.id);
  return null;
}
