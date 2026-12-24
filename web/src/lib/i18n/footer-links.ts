import type { FooterLink, MarketingFooterLinks, MarketingLocale } from "#lib/i18n/marketing-copy.js";
import { marketingHref } from "#lib/i18n/marketing.js";
import type { MarketingPageId } from "#lib/i18n/marketing.js";

export interface FooterLinkLabels {
  readonly readQuran: string;
  readonly bookmarks: string;
  readonly whatsInside: string;
  readonly about: string;
  readonly faq: string;
  readonly contact: string;
  readonly changelog: string;
  readonly privacy: string;
  readonly terms: string;
  readonly dmca: string;
}

interface MarketingLinkSpec {
  readonly id: string;
  readonly page: MarketingPageId;
  readonly label: keyof FooterLinkLabels;
}

const COMPANY_LINKS = [
  { id: "about", page: "about", label: "about" },
  { id: "faq", page: "faq", label: "faq" },
  { id: "contact", page: "contact", label: "contact" },
  { id: "changelog", page: "changelog", label: "changelog" },
] as const satisfies readonly MarketingLinkSpec[];

const LEGAL_LINKS = [
  { id: "privacy", page: "privacy", label: "privacy" },
  { id: "terms", page: "terms", label: "terms" },
  { id: "dmca", page: "dmca", label: "dmca" },
] as const satisfies readonly MarketingLinkSpec[];

function marketingColumn(
  specs: readonly MarketingLinkSpec[],
  locale: MarketingLocale,
  labels: FooterLinkLabels,
): FooterLink[] {
  return specs.flatMap(({ id, page, label }) => {
    const href = marketingHref(page, locale);
    return href ? [{ id, href, label: labels[label] }] : [];
  });
}

export function footerLinksFor(
  locale: MarketingLocale,
  labels: FooterLinkLabels,
  readerHref: `/${string}`,
  bookmarksHref: `/${string}`,
): MarketingFooterLinks {
  const home = marketingHref("home", locale) ?? "/";

  return {
    product: [
      { id: "read", href: readerHref, label: labels.readQuran },
      { id: "bookmarks", href: bookmarksHref, label: labels.bookmarks },
      { id: "inside", href: `${home}#surahs`, label: labels.whatsInside },
    ],
    company: marketingColumn(COMPANY_LINKS, locale, labels),
    legal: marketingColumn(LEGAL_LINKS, locale, labels),
  };
}
