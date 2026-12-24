import type { AuthTransitionContext, AuthTransitionHook } from "#lib/auth/auth-state.svelte.js";
import { setUnsyncedCounter } from "#lib/auth/sign-out-notice.svelte.js";
import { bookmarks } from "#lib/bookmarks/store.svelte.js";
import { scheduleDeviceRegistration } from "#lib/device/register.js";
import { purgeUserCaches } from "#lib/offline/messages.js";
import { preferences } from "#lib/preferences/store.svelte.js";
import { sessions } from "#lib/sessions/store.svelte.js";

const ACCOUNT_TRANSITION_KINDS: ReadonlySet<AuthTransitionContext["kind"]> = new Set([
  "login",
  "oauth",
  "passkey",
  "logout",
  "current-session-terminated",
]);

export function makePurgeHook(): (ctx: AuthTransitionContext) => Promise<void> {
  return async (ctx: AuthTransitionContext): Promise<void> => {
    if (ACCOUNT_TRANSITION_KINDS.has(ctx.kind)) {
      bookmarks.suspendAuth();
      sessions.onAuthTransition();
      preferences.capturePending();
    }
    await purgeUserCaches();
  };
}

const SIGN_IN_KINDS: ReadonlySet<AuthTransitionContext["kind"]> = new Set(["login", "oauth", "passkey"]);

export function installPurgeHook(state: {
  setOnAuthTransition: (hook: AuthTransitionHook) => void;
  readonly user: { readonly id: number } | null;
}): void {
  const purge = makePurgeHook();
  setUnsyncedCounter(() => {
    preferences.capturePending();
    return bookmarks.unsyncedCount + sessions.unsyncedCount + preferences.unsyncedCount;
  });
  state.setOnAuthTransition(async (ctx: AuthTransitionContext): Promise<void> => {
    await purge(ctx);
    if (SIGN_IN_KINDS.has(ctx.kind)) scheduleDeviceRegistration(() => state.user?.id ?? null);
  });
}
