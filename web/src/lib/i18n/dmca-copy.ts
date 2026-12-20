import type { LegalPageCopy } from "#lib/i18n/legal-copy.js";
import { resolveLegalChrome } from "#lib/i18n/legal-copy.js";
import {
  legal_dmca_contact_body,
  legal_dmca_contact_heading,
  legal_dmca_heading,
  legal_dmca_intro_body,
  legal_dmca_intro_heading,
  legal_dmca_notice_body,
  legal_dmca_notice_heading,
  legal_dmca_outro_link,
  legal_dmca_outro_prompt,
  legal_dmca_response_body,
  legal_dmca_response_heading,
  legal_dmca_seo_description,
  legal_dmca_seo_title,
} from "#lib/i18n/m/dmca.js";
import type { MarketingLocale } from "#lib/i18n/marketing-copy.js";

export function resolveDmcaCopy(locale: MarketingLocale): LegalPageCopy {
  return {
    ...resolveLegalChrome(locale),
    seo: {
      title: legal_dmca_seo_title(undefined, { locale }),
      description: legal_dmca_seo_description(undefined, { locale }),
      imageAlt: legal_dmca_seo_title(undefined, { locale }),
    },
    heading: legal_dmca_heading(undefined, { locale }),
    sections: [
      {
        id: "takedowns",
        heading: legal_dmca_intro_heading(undefined, { locale }),
        body: legal_dmca_intro_body(undefined, { locale }),
      },
      {
        id: "notice",
        heading: legal_dmca_notice_heading(undefined, { locale }),
        body: legal_dmca_notice_body(undefined, { locale }),
      },
      {
        id: "review",
        heading: legal_dmca_response_heading(undefined, { locale }),
        body: legal_dmca_response_body(undefined, { locale }),
      },
      {
        id: "contact",
        heading: legal_dmca_contact_heading(undefined, { locale }),
        body: legal_dmca_contact_body(undefined, { locale }),
      },
    ],
    outroPrompt: legal_dmca_outro_prompt(undefined, { locale }),
    outroLink: legal_dmca_outro_link(undefined, { locale }),
  };
}
