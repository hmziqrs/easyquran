import { toast } from "svelte-sonner";

import { DEFAULT_UI_LOCALE, isUiLocale } from "#lib/i18n/locales.js";
import { marketingHref } from "#lib/i18n/marketing.js";
import { getLocale } from "#lib/paraglide/runtime.js";
import { readJSON, writeJSON } from "#lib/storage/index.js";

const SEEN_KEY = "easyquran.analyticsNotice.v1";

function markSeen(): void {
  writeJSON(SEEN_KEY, true);
}

export async function showAnalyticsNotice(): Promise<void> {
  if (readJSON(SEEN_KEY) === true) return;
  const current = getLocale();
  const locale = isUiLocale(current) ? current : DEFAULT_UI_LOCALE;
  const options = { locale } as const;
  const m = await import("#lib/i18n/m/analytics-notice.js");
  const policyHref = marketingHref("privacy", locale) ?? "/privacy";
  toast(m.analytics_notice_title(undefined, options), {
    description: m.analytics_notice_body(undefined, options),
    duration: Number.POSITIVE_INFINITY,
    action: {
      label: m.analytics_notice_policy(undefined, options),
      onClick: () => {
        markSeen();
        window.location.assign(policyHref);
      },
    },
    cancel: {
      label: m.analytics_notice_ok(undefined, options),
      onClick: markSeen,
    },
    onDismiss: markSeen,
  });
}
