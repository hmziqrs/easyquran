import { describe, expect, it } from "vitest";

import { createConsent } from "#lib/stores/consent.svelte.js";

describe("consent for a minor account", () => {
  it("keeps analytics and ads off while the flag is set", () => {
    const c = createConsent();
    c.markAuthResolved();
    expect(c.analytics).toBe(true);
    expect(c.analyticsAllowed).toBe(true);
    c.setMinorAccount(true);
    expect(c.analytics).toBe(false);
    expect(c.analyticsAllowed).toBe(false);
    expect(c.advertising).toBe(false);
    expect(c.consentSettings.analytics_storage).toBe("denied");
    c.setMinorAccount(false);
    expect(c.analytics).toBe(true);
    expect(c.analyticsAllowed).toBe(true);
  });
});

describe("consent while auth status is unknown (A34)", () => {
  it("holds analytics and ads until auth is resolved", () => {
    const c = createConsent();
    expect(c.analytics).toBe(true);
    expect(c.analyticsAllowed).toBe(false);
    expect(c.consentSettings.analytics_storage).toBe("denied");
    expect(c.consentSettings.ad_storage).toBe("denied");
    c.markAuthResolved();
    expect(c.analyticsAllowed).toBe(true);
    expect(c.consentSettings.analytics_storage).toBe("granted");
  });

  it("stays resolved once set, so a later unknown status does not re-hold analytics", () => {
    const c = createConsent();
    c.markAuthResolved();
    c.markAuthResolved();
    expect(c.analyticsAllowed).toBe(true);
  });

  it("a minor stays held even after auth resolves", () => {
    const c = createConsent();
    c.set({ advertising: true });
    c.setMinorAccount(true);
    c.markAuthResolved();
    expect(c.analyticsAllowed).toBe(false);
    expect(c.consentSettings.analytics_storage).toBe("denied");
  });
});
