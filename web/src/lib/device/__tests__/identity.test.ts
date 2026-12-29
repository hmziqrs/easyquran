import { beforeEach, describe, expect, it, vi } from "vitest";

import { isUuidV7 } from "#lib/sync/ids.js";

import { deviceIdFor } from "#lib/device/identity.js";

vi.mock("$app/env", () => ({ browser: true }));
vi.mock("$app/env/public", () => ({ PUBLIC_API_BASE_URL: "/api", PUBLIC_FCM_VAPID_KEY: "" }));

describe("device id", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("is stable per account, and accounts share nothing", () => {
    const first = deviceIdFor("7");
    expect(isUuidV7(first)).toBe(true);
    expect(deviceIdFor("7")).toBe(first);
    expect(deviceIdFor("9")).not.toBe(first);
  });
});
