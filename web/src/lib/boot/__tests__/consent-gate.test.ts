import { beforeEach, describe, expect, it, vi } from "vitest";

import { consent } from "#lib/stores/consent.svelte.js";

import { startAnalytics } from "#lib/boot/analytics.js";
import { startCrashReporting } from "#lib/boot/crash-reporting.js";

vi.mock("$app/env", () => ({ browser: true }));

const loaded = vi.hoisted(() => ({ count: 0, exceptions: 0 }));

vi.mock("#lib/firebase/analytics.js", () => {
  loaded.count += 1;
  return {
    initAnalytics: () => Promise.resolve(),
    setConsentState: () => Promise.resolve(),
    setAnalyticsCollectionEnabled: () => Promise.resolve(),
    pageView: () => Promise.resolve(),
    logException: () => {
      loaded.exceptions += 1;
      return Promise.resolve();
    },
  };
});

describe("consent gate", () => {
  beforeEach(() => {
    consent.setMinorAccount(true);
  });

  it("loads nothing until auth resolves to a non-minor account", async () => {
    const stop = startAnalytics();
    const stopCrash = startCrashReporting();
    window.dispatchEvent(new ErrorEvent("error", { message: "boom" }));
    await vi.dynamicImportSettled();
    expect(loaded.count).toBe(0);
    expect(loaded.exceptions).toBe(0);

    consent.markAuthResolved();
    await vi.dynamicImportSettled();
    expect(loaded.count).toBe(0);

    consent.setMinorAccount(false);
    await vi.dynamicImportSettled();
    expect(loaded.count).toBe(1);

    window.dispatchEvent(new ErrorEvent("error", { message: "boom" }));
    await vi.dynamicImportSettled();
    expect(loaded.exceptions).toBe(1);
    stop();
    stopCrash();
  });
});
