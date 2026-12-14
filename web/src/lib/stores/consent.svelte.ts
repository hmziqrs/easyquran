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

// eslint-disable-next-line anti-slop/no-unknown-parameters -- raw is the untyped localStorage JSON boundary (readJSON → JSON.parse); this function is the parser (asObject + strict field comparisons)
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
  /** Analytics may leave the device now: preference on, not a minor, auth status resolved. */
  readonly analyticsAllowed: boolean;
  readonly consentSettings: ConsentSettings;
  set(patch: ConsentPatch): void;
  hydrate(): void;
  /** Signed-in account is a declared minor (A34): analytics and ads stay off, whatever is stored. */
  setMinorAccount(on: boolean): void;
  /**
   * Auth status has left "unknown" (A34). Until then analytics and ads are held off, so a
   * signed-in minor's first page view cannot leave before the flag is known. Latches once set.
   */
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

  /** Analytics and ads are held while the account is a minor or its status is still unknown. */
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
