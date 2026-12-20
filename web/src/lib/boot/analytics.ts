import { consent } from "#lib/stores/consent.svelte.js";

export function startAnalytics(): () => void {
  let fbAnalytics: typeof import("#lib/firebase/analytics.js") | undefined;
  let loading = false;

  const load = async (): Promise<void> => {
    if (loading) return;
    loading = true;
    try {
      fbAnalytics = await import("#lib/firebase/analytics.js");
      await fbAnalytics.initAnalytics();
      applyConsent();
      if (consent.analyticsAllowed) void fbAnalytics.pageView(location.pathname);
    } catch {
      void 0;
    }
  };

  function applyConsent(): void {
    if (!fbAnalytics) {
      if (consent.analyticsAllowed) void load();
      return;
    }
    void fbAnalytics.setConsentState(consent.consentSettings);
    void fbAnalytics.setAnalyticsCollectionEnabled(consent.analyticsAllowed);
  }

  window.addEventListener("easyquran:consent", applyConsent);
  applyConsent();

  return () => {
    window.removeEventListener("easyquran:consent", applyConsent);
  };
}
