import { describe, expect, it, vi } from "vitest";

import { throwForFailure } from "#lib/sync/round-status.js";
import { SyncPausedError } from "#lib/sync/types.js";

function refuse(error: { readonly message?: string; readonly context?: Record<string, unknown> }) {
  const onAccountMismatch = vi.fn();
  const run = (): never =>
    throwForFailure(
      "bookmarks sync",
      { ok: false, status: 403, data: null, error: { code: "AUTH_006", ...error } } as never,
      { mismatchMessage: "Bookmark sync account changed", onAccountMismatch },
    );
  expect(run).toThrow(SyncPausedError);
  return onAccountMismatch;
}

describe("throwForFailure on a 403", () => {
  it("reports an account change from the reason alone, as release servers send it", () => {
    expect(refuse({ context: { reason: "account_changed" } })).toHaveBeenCalledOnce();
  });

  it("still reports an account change from the older message", () => {
    expect(refuse({ message: "Bookmark sync account changed" })).toHaveBeenCalledOnce();
  });

  it("does not report an account change for any other refusal", () => {
    expect(refuse({ context: { reason: "banned" } })).not.toHaveBeenCalled();
  });
});
