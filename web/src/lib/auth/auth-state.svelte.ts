import { browser } from "$app/env";

import { authClient, type AuthClient, type SessionProbeResult, type UserProfile } from "#lib/auth/auth-client.js";
import { clearSignOutNotice } from "#lib/auth/sign-out-notice.svelte.js";
import { readRaw, removeRaw, writeRaw } from "#lib/storage/safe-storage.js";

const SESSION_HINT_KEY = "eq.auth.session-hint";

function hasSessionHint(): boolean {
  return readRaw("local", SESSION_HINT_KEY) !== null;
}

function newSessionHintNonce(): string {
  const uuid = globalThis.crypto?.randomUUID?.();
  if (uuid) return uuid;
  return `hint-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

export type AuthStatus = "unknown" | "anonymous" | "authenticated";

export type AuthTransitionKind =
  | "login"
  | "logout"
  | "oauth"
  | "passkey"
  | "session-rotated"
  | "two-fa-verify"
  | "two-fa-disable"
  | "current-session-terminated";

export interface AuthTransitionContext {
  readonly kind: AuthTransitionKind;
}

export type AuthTransitionHook = (ctx: AuthTransitionContext) => Promise<void> | void;

export const SESSION_PROBE_INTERVAL_MS = 60_000;

class AuthState {
  #status = $state<AuthStatus>("unknown");
  #user = $state<UserProfile | null>(null);
  #twoFaPending = $state(false);
  #sessionExpired = $state(false);
  #hydrated = false;
  #hintListener: ((event: StorageEvent) => void) | null = null;
  #probeInFlight: Promise<SessionProbeResult> | null = null;
  #probeTimer: ReturnType<typeof setInterval> | null = null;
  #onAuthTransition: AuthTransitionHook | null = null;
  readonly #client: AuthClient;

  constructor(client: AuthClient = authClient) {
    this.#client = client;
  }

  get status(): AuthStatus {
    return this.#status;
  }

  get user(): UserProfile | null {
    return this.#user;
  }

  get authenticated(): boolean {
    return this.#status === "authenticated";
  }

  get anonymous(): boolean {
    return this.#status === "anonymous";
  }

  get unknown(): boolean {
    return this.#status === "unknown";
  }

  get twoFaPending(): boolean {
    return this.#twoFaPending;
  }

  get sessionExpired(): boolean {
    return this.#sessionExpired;
  }

  get hydrated(): boolean {
    return this.#hydrated;
  }

  setOnAuthTransition(hook: AuthTransitionHook | null): void {
    this.#onAuthTransition = hook;
  }

  #startSessionProbeTimer(): void {
    if (!browser || this.#probeTimer !== null) return;
    this.#probeTimer = setInterval(() => {
      if (this.#status !== "authenticated") return;
      void this.probe();
    }, SESSION_PROBE_INTERVAL_MS);
  }

  #stopSessionProbeTimer(): void {
    if (this.#probeTimer === null) return;
    clearInterval(this.#probeTimer);
    this.#probeTimer = null;
  }

  probe(): Promise<SessionProbeResult> {
    if (this.#probeInFlight) return this.#probeInFlight;
    this.#probeInFlight = (async () => {
      try {
        const result = await this.#client.getUser();
        await this.#applyProbe(result);
        return result;
      } finally {
        this.#probeInFlight = null;
      }
    })();
    return this.#probeInFlight;
  }

  hydrate(opts: { force?: boolean } = {}): void {
    if (this.#hydrated || !browser) return;
    this.#hydrated = true;
    this.#installHintListener();
    if (!opts.force && !hasSessionHint()) {
      this.#status = "anonymous";
      return;
    }
    void this.probe();
  }

  setUser(user: UserProfile | null): void {
    this.#user = user;
    this.#status = user ? "authenticated" : "anonymous";
    if (user) {
      this.#sessionExpired = false;
      clearSignOutNotice();
      writeRaw("local", SESSION_HINT_KEY, newSessionHintNonce());
      this.#startSessionProbeTimer();
    } else {
      this.#stopSessionProbeTimer();
      removeRaw("local", SESSION_HINT_KEY);
    }
  }

  setTwoFaPending(pending: boolean): void {
    this.#twoFaPending = pending;
  }

  setUnknown(): void {
    this.#stopSessionProbeTimer();
    this.#status = "unknown";
    this.#user = null;
    this.#twoFaPending = false;
  }

  async transition(ctx: AuthTransitionContext): Promise<void> {
    if (this.#onAuthTransition) await this.#onAuthTransition(ctx);
  }

  notifySessionLost(): void {
    if (this.#status !== "authenticated") return;
    this.#client.clearCsrf();
    void this.probe();
  }

  reset(): void {
    this.#stopSessionProbeTimer();
    this.#status = "unknown";
    this.#user = null;
    this.#twoFaPending = false;
    this.#sessionExpired = false;
    this.#probeInFlight = null;
    this.#hydrated = false;
    removeRaw("local", SESSION_HINT_KEY);
  }

  #installHintListener(): void {
    if (this.#hintListener !== null) return;
    const onHint = (event: StorageEvent): void => {
      if (event.key !== SESSION_HINT_KEY) return;
      if (event.newValue === null) {
        void this.#terminate(false);
        return;
      }
      void this.probe();
    };
    this.#hintListener = onHint;
    window.addEventListener("storage", onHint);
  }

  dispose(): void {
    this.#stopSessionProbeTimer();
    if (this.#hintListener === null) return;
    window.removeEventListener("storage", this.#hintListener);
    this.#hintListener = null;
  }

  async #terminate(banner: boolean): Promise<void> {
    if (this.#status !== "authenticated") return;
    this.#stopSessionProbeTimer();
    this.#client.clearCsrf();
    if (banner) this.#sessionExpired = true;
    this.#status = "anonymous";
    this.#user = null;
    this.#twoFaPending = false;
    removeRaw("local", SESSION_HINT_KEY);
    await this.transition({ kind: "current-session-terminated" });
  }

  async #applyProbe(result: SessionProbeResult): Promise<void> {
    if (result.kind === "authenticated") {
      const previous = this.#user;
      if (previous !== null && previous.id !== result.user.id) {
        await this.transition({ kind: "login" });
      }
      this.#status = "authenticated";
      this.#user = result.user;
      this.#twoFaPending = false;
      this.#sessionExpired = false;
      this.#startSessionProbeTimer();
      clearSignOutNotice();
      if (readRaw("local", SESSION_HINT_KEY) === null) {
        writeRaw("local", SESSION_HINT_KEY, newSessionHintNonce());
      }
    } else if (result.kind === "anonymous") {
      if (this.#status === "authenticated") {
        await this.#terminate(true);
        return;
      }
      this.#stopSessionProbeTimer();
      this.#status = "anonymous";
      this.#user = null;
      this.#twoFaPending = false;
      removeRaw("local", SESSION_HINT_KEY);
    }
  }
}

export function createAuthState(client: AuthClient = authClient): AuthState {
  return new AuthState(client);
}

export const authState: AuthState = createAuthState();
