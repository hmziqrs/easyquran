import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("$app/env", () => ({ browser: true }));
vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: "https://eq.test/api",
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

import {
  armSignOutNotice,
  clearSignOutNotice,
  consumeSignOutNotice,
  signOutNoticeArmed,
} from "#lib/auth/sign-out-notice.svelte.js";

function counter(unsynced: number): () => number {
  return () => unsynced;
}

beforeEach(() => {
  clearSignOutNotice();
});

describe("sign-out notice state (§9.5, EC-14)", () => {
  it("arms only when the signing-out account still holds unsynced rows", () => {
    armSignOutNotice(7, counter(2));
    expect(signOutNoticeArmed()).toBe(true);

    armSignOutNotice(7, counter(0));
    expect(signOutNoticeArmed()).toBe(false);
  });

  it("a null owner (already signed out) disarms", () => {
    armSignOutNotice(7, counter(1));
    armSignOutNotice(null, counter(1));
    expect(signOutNoticeArmed()).toBe(false);
  });

  it("consume is one-shot: a second read sees the cleared state", () => {
    armSignOutNotice(7, counter(1));
    expect(consumeSignOutNotice()).toBe(true);
    expect(consumeSignOutNotice()).toBe(false);
  });

  it("a later sign-in edge invalidates an unread notice", () => {
    armSignOutNotice(7, counter(1));
    clearSignOutNotice();
    expect(consumeSignOutNotice()).toBe(false);
  });
});
