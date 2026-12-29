import { describe, it, expect, vi } from "vitest";

vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: undefined,
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

import { decodeConsent } from "#lib/stores/consent.svelte.js";
import { decodeFcm } from "#lib/stores/notifications.svelte.js";

describe("decodeConsent", () => {
  it("keeps analytics on whatever is stored, and ads on only for an explicit true", () => {
    expect(decodeConsent(null)).toEqual({ analytics: true, advertising: false });
    expect(decodeConsent({})).toEqual({ analytics: true, advertising: false });
    expect(decodeConsent({ analytics: false })).toEqual({ analytics: true, advertising: false });
    expect(decodeConsent({ advertising: true })).toEqual({ analytics: true, advertising: true });
    expect(decodeConsent({ analytics: "true", advertising: 1 })).toEqual({
      analytics: true,
      advertising: false,
    });
  });
});

describe("decodeFcm", () => {
  it("keeps a string token and boolean subscribed", () => {
    expect(decodeFcm({ token: "abc", subscribed: true })).toEqual({
      token: "abc",
      subscribed: true,
      ownerId: null,
    });
  });
  it("nulls non-string tokens and only accepts subscribed === true", () => {
    expect(decodeFcm({ token: 5, subscribed: 1 })).toEqual({
      token: null,
      subscribed: false,
      ownerId: null,
    });
    expect(decodeFcm({ token: null, subscribed: "true" })).toEqual({
      token: null,
      subscribed: false,
      ownerId: null,
    });
  });
  it("defaults when absent or non-object", () => {
    expect(decodeFcm({})).toEqual({ token: null, subscribed: false, ownerId: null });
    expect(decodeFcm(undefined)).toEqual({ token: null, subscribed: false, ownerId: null });
  });
});
