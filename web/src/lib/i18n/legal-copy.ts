import { legal_eyebrow, legal_updated, legal_updated_date } from "#lib/i18n/m/legal.js";
import type { MarketingLocale, MarketingSeoCopy } from "#lib/i18n/marketing-copy.js";

export interface LegalSection {
  id: string;
  heading: string;
  body: string;
}

export interface LegalPageCopy {
  seo: MarketingSeoCopy;
  eyebrow: string;
  heading: string;
  updated: string;
  sections: LegalSection[];
  outroPrompt: string;
  outroLink: string;
}

export function resolveLegalChrome(locale: MarketingLocale) {
  return {
    eyebrow: legal_eyebrow(undefined, { locale }),
    updated: legal_updated({ date: legal_updated_date(undefined, { locale }) }, { locale }),
  };
}
