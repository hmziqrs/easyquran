import { browser } from "$app/env";

import { authClient, type AuthClient, type SessionProbeResult, type UserProfile } from "#lib/auth/auth-client.js";
import { clearSignOutNotice } from "#lib/auth/sign-out-notice.svelte.js";
import { readRaw, removeRaw, writeRaw } from "#lib/storage/safe-storage.js";

const SESSION_HINT_KEY = "eq.auth.session-hint";
const SESSION_OWNER_KEY = "eq.auth.session-owner";

export const UNKNOWN_RETRY_BASE_MS = 2_000;
export const UNKNOWN_RETRY_MAX_MS = 60_000;
const STALE_PROBE_RETRIES = 3;

export interface SessionHint {
  readonly nonce: string;
  readonly userId: number | null;
}

function readHintNonce(): string | null {
  return readRaw("local", SESSION_HINT_KEY);
}

function forgetSessionHint(): void {
  removeRaw("local", SESSION_OWNER_KEY);
  removeRaw("local", SESSION_HINT_KEY);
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
  #retryTimer: ReturnType<typeof setTimeout> | null = null;
  #retryDelay = UNKNOWN_RETRY_BASE_MS;
  #onlineListener: (() => void) | null = null;
  #generation = 0;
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

  get sessionHint(): SessionHint | null {
    const nonce = readHintNonce();
    if (nonce === null) return null;
    const userId = Number(readRaw("local", SESSION_OWNER_KEY));
    return { nonce, userId: Number.isSafeInteger(userId) && userId > 0 ? userId : null };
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

  #scheduleRetry(): void {
    if (!browser || this.#retryTimer !== null) return;
    this.#retryTimer = setTimeout(() => {
      this.#retryTimer = null;
      if (this.#status === "unknown") void this.probe();
    }, this.#retryDelay);
    this.#retryDelay = Math.min(this.#retryDelay * 2, UNKNOWN_RETRY_MAX_MS);
  }

  #cancelRetry(): void {
    if (this.#retryTimer !== null) clearTimeout(this.#retryTimer);
    this.#retryTimer = null;
    this.#retryDelay = UNKNOWN_RETRY_BASE_MS;
  }

  probe(): Promise<SessionProbeResult> {
    if (this.#probeInFlight) return this.#probeInFlight;
    const run: Promise<SessionProbeResult> = this.#probeCurrent(0).finally(() => {
      if (this.#probeInFlight === run) this.#probeInFlight = null;
    });
    this.#probeInFlight = run;
    return run;
  }

  async #probeCurrent(attempt: number): Promise<SessionProbeResult> {
    const generation = this.#generation;
    const nonce = readHintNonce();
    const result = await this.#client.getUser();
    if (generation === this.#generation && nonce === readHintNonce()) {
      await this.#applyProbe(result, generation);
      return result;
    }
    if (attempt < STALE_PROBE_RETRIES) return this.#probeCurrent(attempt + 1);
    return { kind: "unknown" };
  }

  hydrate(opts: { force?: boolean } = {}): void {
    if (this.#hydrated || !browser) return;
    this.#hydrated = true;
    this.#installListeners();
    if (!opts.force && readHintNonce() === null) {
      this.#status = "anonymous";
      return;
    }
    void this.probe();
  }

  setUser(user: UserProfile | null): void {
    this.#generation += 1;
    this.#cancelRetry();
    this.#user = user;
    this.#status = user ? "authenticated" : "anonymous";
    if (user) {
      this.#sessionExpired = false;
      clearSignOutNotice();
      writeRaw("local", SESSION_OWNER_KEY, String(user.id));
      writeRaw("local", SESSION_HINT_KEY, newSessionHintNonce());
      this.#startSessionProbeTimer();
    } else {
      this.#stopSessionProbeTimer();
      forgetSessionHint();
    }
  }

  setTwoFaPending(pending: boolean): void {
    this.#twoFaPending = pending;
  }

  setUnknown(): void {
    this.#generation += 1;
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
    this.#generation += 1;
    this.#cancelRetry();
    this.#stopSessionProbeTimer();
    this.#status = "unknown";
    this.#user = null;
    this.#twoFaPending = false;
    this.#sessionExpired = false;
    this.#probeInFlight = null;
    this.#hydrated = false;
    forgetSessionHint();
  }

  #installListeners(): void {
    if (this.#hintListener !== null) return;
    const onHint = (event: StorageEvent): void => {
      if (event.key !== SESSION_HINT_KEY) return;
      if (event.newValue === null && readHintNonce() === null) {
        void this.#terminate(false);
        return;
      }
      void this.probe();
    };
    const onOnline = (): void => {
      if (this.#status !== "unknown") return;
      this.#cancelRetry();
      void this.probe();
    };
    this.#hintListener = onHint;
    this.#onlineListener = onOnline;
    window.addEventListener("storage", onHint);
    window.addEventListener("online", onOnline);
  }

  dispose(): void {
    this.#stopSessionProbeTimer();
    this.#cancelRetry();
    if (this.#hintListener !== null) window.removeEventListener("storage", this.#hintListener);
    if (this.#onlineListener !== null) window.removeEventListener("online", this.#onlineListener);
    this.#hintListener = null;
    this.#onlineListener = null;
  }

  async #terminate(banner: boolean): Promise<void> {
    if (this.#status === "anonymous") return;
    this.#generation += 1;
    this.#cancelRetry();
    this.#stopSessionProbeTimer();
    this.#client.clearCsrf();
    if (banner) this.#sessionExpired = true;
    this.#status = "anonymous";
    this.#user = null;
    this.#twoFaPending = false;
    forgetSessionHint();
    await this.transition({ kind: "current-session-terminated" });
  }

  async #applyProbe(result: SessionProbeResult, generation: number): Promise<void> {
    if (result.kind === "authenticated") {
      const previous = this.#user;
      if (previous !== null && previous.id !== result.user.id) {
        await this.transition({ kind: "login" });
        if (generation !== this.#generation) return;
      }
      this.#cancelRetry();
      writeRaw("local", SESSION_OWNER_KEY, String(result.user.id));
      this.#status = "authenticated";
      this.#user = result.user;
      this.#twoFaPending = false;
      this.#sessionExpired = false;
      this.#startSessionProbeTimer();
      clearSignOutNotice();
      if (readHintNonce() === null) writeRaw("local", SESSION_HINT_KEY, newSessionHintNonce());
    } else if (result.kind === "anonymous") {
      if (this.#status === "authenticated") {
        await this.#terminate(true);
        return;
      }
      this.#cancelRetry();
      this.#stopSessionProbeTimer();
      this.#status = "anonymous";
      this.#user = null;
      this.#twoFaPending = false;
      forgetSessionHint();
    } else if (this.#status === "unknown") {
      this.#scheduleRetry();
    }
  }
}

export function createAuthState(client: AuthClient = authClient): AuthState {
  return new AuthState(client);
}

export const authState: AuthState = createAuthState();
