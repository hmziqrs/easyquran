import { browser } from "$app/env";
import type { ConsentSettings } from "firebase/analytics";

import { asObject, readJSON, writeJSON } from "#lib/storage/index.js";

const STORAGE_KEY = "easyquran.consent";
export { STORAGE_KEY as CONSENT_STORAGE_KEY };

export interface ConsentFlags {
  analytics: boolean;
  advertising: boolean;
}

export type ConsentPatch = Partial<Pick<ConsentFlags, "advertising">>;

const DEFAULT_FLAGS: ConsentFlags = {
  analytics: true,
  advertising: false,
};

export function decodeConsent(raw: unknown): ConsentFlags {
  const stored = asObject(raw);
  if (!stored) return { ...DEFAULT_FLAGS };
  return {
    analytics: DEFAULT_FLAGS.analytics,
    advertising: stored.advertising === true ? true : DEFAULT_FLAGS.advertising,
  };
}

export interface Consent {
  readonly current: Readonly<ConsentFlags>;
  readonly analytics: boolean;
  readonly advertising: boolean;
  readonly analyticsAllowed: boolean;
  readonly consentSettings: ConsentSettings;
  set(patch: ConsentPatch): void;
  hydrate(): void;
  setMinorAccount(on: boolean): void;
  markAuthResolved(): void;
}

export function createConsent(): Consent {
  let flags = $state<ConsentFlags>({ ...DEFAULT_FLAGS });
  let hydrated = false;
  let minorAccount = $state(false);
  let authResolved = $state(false);

  const set = (patch: ConsentPatch): void => {
    if (patch.advertising !== undefined) flags.advertising = patch.advertising;
    if (browser) {
      writeJSON(STORAGE_KEY, flags);
      window.dispatchEvent(new CustomEvent("easyquran:consent", { detail: patch }));
    }
  };

  const held = (): boolean => minorAccount || !authResolved;

  return {
    get current(): Readonly<ConsentFlags> {
      return flags;
    },
    get analytics(): boolean {
      return !minorAccount;
    },
    get advertising(): boolean {
      return flags.advertising && !minorAccount;
    },
    get analyticsAllowed(): boolean {
      return !held();
    },
    get consentSettings(): ConsentSettings {
      const g = (on: boolean) => (on ? "granted" : "denied");
      return {
        ad_storage: g(flags.advertising && !held()),
        ad_user_data: g(flags.advertising && !held()),
        ad_personalization: g(flags.advertising && !held()),
        analytics_storage: g(!held()),
        functionality_storage: "granted",
        security_storage: "granted",
      };
    },
    set,
    hydrate(): void {
      if (hydrated || !browser) return;
      hydrated = true;
      flags = { ...decodeConsent(readJSON(STORAGE_KEY)) };
    },
    setMinorAccount(on: boolean): void {
      if (minorAccount === on) return;
      minorAccount = on;
      if (browser) window.dispatchEvent(new CustomEvent("easyquran:consent", { detail: {} }));
    },
    markAuthResolved(): void {
      if (authResolved) return;
      authResolved = true;
      if (browser) window.dispatchEvent(new CustomEvent("easyquran:consent", { detail: {} }));
    },
  };
}

export const consent = createConsent();
