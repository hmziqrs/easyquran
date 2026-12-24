import { browser, version as buildVersion } from "$app/env";
import { updated } from "$app/state";

import { registerServiceWorker } from "#lib/boot/service-worker.js";
import {
  PREPARE_RELOAD,
  PREPARE_RELOAD_EVENT,
  requestWorkerVersion,
  SKIP_WAITING,
  SW_BROADCAST_CHANNEL,
  UPDATE_BROADCAST_CHANNEL,
  UPDATE_TAKEOVER,
} from "#lib/offline/messages.js";
import { readRaw, removeRaw, writeRaw } from "#lib/storage/index.js";

const RELOAD_GUARD = "easyquran.reload-guard";
const LEGACY_PAINT_KEY = "easyquran.update.waiting";
const DISMISS_KEY = "easyquran.update.dismissed";
const DISMISS_UNKNOWN = "*";
const UPDATE_CHECK_INTERVAL_MS = 5 * 60_000;
const MAX_REGISTRATION_ATTEMPTS = 4;
const INTERACTION_EVENTS = ["pointerdown", "keydown", "pointermove", "wheel", "touchstart"] as const;

class UpdateStore {
  #waiting = $state(false);
  #controllerVersion = $state<string | null>(null);
  #waitingVersion = $state<string | null>(null);
  #dismissalRecord = $state<string | null>(null);

  #hydrated = false;
  #reloadArmed = false;
  #silentSpent = false;
  #waitingWorker: ServiceWorker | null = null;
  #silentTarget = $state.raw<ServiceWorker | null>(null);
  #silentToken = 0;
  #interacted = false;
  #registration: ServiceWorkerRegistration | null = null;
  #registrationPending: Promise<ServiceWorkerRegistration | null> | null = null;
  #registrationAttempts = 0;
  #generation = 0;
  #retryCleanup: (() => void) | null = null;
  #fallbackCleanup: (() => void) | null = null;
  #channel: BroadcastChannel | null = null;
  #cleanups: Array<() => void> = [];
  #lastUpdateCheckAt: number | null = null;
  #updateCheckInFlight: Promise<void> | null = null;
  #versionFallbackWired = false;
  #fallbackMode = $state(false);
  #checking = $state(false);

  get waiting(): boolean {
    return this.#waiting;
  }

  get available(): boolean {
    return this.#computeAvailable();
  }

  get installedVersion(): string | null {
    return this.#controllerVersion;
  }

  get waitingVersion(): string | null {
    return this.#waitingVersion;
  }

  get latestVersion(): string {
    return buildVersion;
  }

  get checking(): boolean {
    return this.#checking;
  }

  async checkNow(): Promise<void> {
    if (!browser || this.#checking) return;
    this.#checking = true;
    try {
      if (!("serviceWorker" in navigator)) {
        await updated.check().catch(() => {});
        return;
      }
      if (this.#fallbackMode) await this.#retryRegistration();
      const reg = this.#fallbackMode ? null : await this.#getRegistration();
      if (!reg) {
        await updated.check().catch(() => {});
        return;
      }
      try {
        await reg.update();
      } catch {}
      this.#syncWaiting(reg);
    } finally {
      this.#checking = false;
    }
  }

  get dismissed(): boolean {
    if (this.#fallbackMode) return this.#dismissalRecord === this.#fallbackDismissalKey();
    if (!this.#waiting) return false;
    const version = this.#waitingVersion;
    if (version !== null) return this.#dismissalRecord === `v:${version}`;
    return this.#dismissalRecord === DISMISS_UNKNOWN;
  }

  #fallbackDismissalKey(): string {
    return `v:${buildVersion}`;
  }

  #computeAvailable(): boolean {
    if (!browser) return false;
    if (!("serviceWorker" in navigator)) return updated.current;
    if (!this.#waiting) return false;
    if (this.#silentTarget !== null) return false;
    const controller = this.#controllerVersion;
    const candidate = this.#waitingVersion;
    if (controller === null || candidate === null) return true;
    return controller !== candidate;
  }

  hydrate(): void {
    if (this.#hydrated || !browser) return;
    this.#hydrated = true;

    if (readRaw("session", RELOAD_GUARD) !== null) {
      removeRaw("session", RELOAD_GUARD);
      this.#silentSpent = true;
    }
    const storedDismissal = readRaw("session", DISMISS_KEY);
    this.#dismissalRecord = storedDismissal;

    if ("BroadcastChannel" in globalThis) {
      this.#channel = new BroadcastChannel(UPDATE_BROADCAST_CHANNEL);
      this.#channel.addEventListener("message", (event) => {
        if (event.data?.type === PREPARE_RELOAD) this.#armReloadGuard();
      });
      this.#cleanups.push(() => this.#channel?.close());

      const swChannel = new BroadcastChannel(SW_BROADCAST_CHANNEL);
      swChannel.addEventListener("message", (event) => {
        if (event.data?.type === UPDATE_TAKEOVER) this.#evaluateReload();
      });
      this.#cleanups.push(() => swChannel.close());
    }

    removeRaw("local", LEGACY_PAINT_KEY);

    this.#wireInteractionListeners();

    if ("serviceWorker" in navigator) {
      void this.#wireServiceWorker();
    } else {
      this.#wireVersionFallback();
    }
  }

  #wireInteractionListeners(): void {
    const onInteract = (): void => {
      this.#interacted = true;
    };
    for (const type of INTERACTION_EVENTS) {
      window.addEventListener(type, onInteract, { passive: true });
      this.#cleanups.push(() => window.removeEventListener(type, onInteract));
    }
  }

  async #wireServiceWorker(): Promise<void> {
    const generation = this.#generation;
    const reg = await this.#getRegistration();
    if (generation !== this.#generation) return;
    if (!reg) {
      this.#wireVersionFallback();
      this.#wireRegistrationRetry();
      return;
    }
    await this.#wireRegistration(reg);
  }

  #wireRegistrationRetry(): void {
    if (this.#retryCleanup) return;
    const retry = (): void => {
      void this.#retryRegistration();
    };
    const onVisibility = (): void => {
      if (document.visibilityState === "visible") retry();
    };
    window.addEventListener("online", retry);
    document.addEventListener("visibilitychange", onVisibility);
    this.#retryCleanup = () => {
      window.removeEventListener("online", retry);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }

  #stopRegistrationRetry(): void {
    this.#retryCleanup?.();
    this.#retryCleanup = null;
  }

  async #retryRegistration(): Promise<void> {
    if (!this.#fallbackMode) return;
    const generation = this.#generation;
    const reg = await this.#getRegistration();
    if (generation !== this.#generation || !this.#fallbackMode) return;
    if (!reg) {
      if (this.#registrationAttempts >= MAX_REGISTRATION_ATTEMPTS) this.#stopRegistrationRetry();
      return;
    }
    this.#stopRegistrationRetry();
    this.#fallbackCleanup?.();
    this.#fallbackCleanup = null;
    this.#versionFallbackWired = false;
    this.#fallbackMode = false;
    await this.#wireRegistration(reg);
  }

  async #wireRegistration(reg: ServiceWorkerRegistration): Promise<void> {
    this.#syncWaiting(reg, true);
    this.#lastUpdateCheckAt = Date.now();
    reg.addEventListener("updatefound", this.#onUpdateFound);

    const onControllerChange = (): void => {
      this.#resetDismissal();
      this.#controllerVersion = null;
      const reg2 = this.#registration;
      const active = navigator.serviceWorker.controller ?? reg2?.active ?? null;
      if (active) this.#queryControllerVersion(active);
      this.#syncWaiting(reg2);
      const ctrl = navigator.serviceWorker.controller;
      if (ctrl) this.#evaluateReload();
    };
    navigator.serviceWorker.addEventListener("controllerchange", onControllerChange);

    const onVisibility = (): void => {
      if (document.visibilityState !== "visible") return;
      this.#syncWaiting(this.#registration);
      void this.#checkServiceWorkerUpdate();
    };
    document.addEventListener("visibilitychange", onVisibility);

    this.#cleanups.push(
      () => reg.removeEventListener("updatefound", this.#onUpdateFound),
      () => navigator.serviceWorker.removeEventListener("controllerchange", onControllerChange),
      () => document.removeEventListener("visibilitychange", onVisibility),
    );

    const controller = navigator.serviceWorker.controller ?? reg.active ?? null;
    if (controller) this.#queryControllerVersion(controller);

    const waiting = reg.waiting;
    if (waiting && !this.#reloadArmed && !this.#silentSpent && !this.#interacted) {
      await this.#attemptSilentAdoption(waiting);
    }
  }

  #wireVersionFallback(): void {
    if (this.#versionFallbackWired) return;
    this.#versionFallbackWired = true;
    this.#fallbackMode = true;
    const check = (): void => {
      void updated.check().catch(() => {});
    };
    const onVisibility = (): void => {
      if (document.visibilityState === "visible") check();
    };
    const attemptSilent = (): void => {
      if (!this.#fallbackMode) return;
      if (!updated.current) return;
      if (this.#reloadArmed || this.#silentSpent) return;
      if (this.#interacted) return;
      this.#armReloadGuard();
      if (this.#interacted) {
        this.#reloadArmed = false;
        removeRaw("session", RELOAD_GUARD);
        return;
      }
      window.location.reload();
    };
    void updated
      .check()
      .catch(() => {})
      .then(attemptSilent);
    document.addEventListener("visibilitychange", onVisibility);
    this.#fallbackCleanup = () => document.removeEventListener("visibilitychange", onVisibility);
  }

  #checkServiceWorkerUpdate(): Promise<void> {
    if (this.#updateCheckInFlight) return this.#updateCheckInFlight;
    const now = Date.now();
    if (this.#lastUpdateCheckAt !== null && now - this.#lastUpdateCheckAt < UPDATE_CHECK_INTERVAL_MS) {
      return Promise.resolve();
    }
    this.#lastUpdateCheckAt = now;
    const run = (async (): Promise<void> => {
      const reg = await this.#getRegistration();
      if (!reg) return;
      try {
        await reg.update();
      } catch {}
      this.#syncWaiting(reg);
    })();
    this.#updateCheckInFlight = run;
    const clearInFlight = (): void => {
      if (this.#updateCheckInFlight === run) this.#updateCheckInFlight = null;
    };
    void run.then(clearInFlight, clearInFlight);
    return run;
  }

  readonly #onUpdateFound = (): void => {
    const installing = this.#registration?.installing;
    if (!installing) {
      this.#syncWaiting(this.#registration);
      return;
    }
    installing.addEventListener("statechange", () => {
      this.#syncWaiting(this.#registration);
    });
  };

  #syncWaiting(reg: ServiceWorkerRegistration | null | undefined, initial = false): void {
    const next = reg?.waiting ?? null;
    const changed = this.#waitingWorker !== next;
    this.#waitingWorker = next;
    this.#waiting = next !== null;
    if (changed) {
      this.#waitingVersion = null;
      if (!initial) this.#resetDismissal();
    }
    if (this.#silentTarget !== null && next !== this.#silentTarget) this.#silentTarget = null;
    if (next !== null && changed) this.#queryWaitingVersion(next);
  }

  #queryControllerVersion(worker: ServiceWorker): void {
    void requestWorkerVersion(worker).then((version) => {
      const current = navigator.serviceWorker.controller ?? this.#registration?.active ?? null;
      if (current !== worker) return;
      if (version === null) return;
      this.#controllerVersion = version;
    });
  }

  #queryWaitingVersion(worker: ServiceWorker): void {
    void requestWorkerVersion(worker).then((version) => {
      if (this.#waitingWorker !== worker) return;
      if (version === null) return;
      this.#waitingVersion = version;
      if (version === this.#controllerVersion && this.#controllerVersion !== null) {
        this.#resetDismissal();
      }
    });
  }

  async #attemptSilentAdoption(waiting: ServiceWorker): Promise<void> {
    const token = ++this.#silentToken;
    this.#armReloadGuard();
    this.#silentTarget = waiting;
    if (this.#interacted) {
      this.#abortSilentAdoption(token);
      return;
    }
    try {
      waiting.postMessage({ type: SKIP_WAITING });
    } catch {
      this.#abortSilentAdoption(token);
      return;
    }
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
    if (token !== this.#silentToken) return;
    if (this.#interacted || this.#silentTarget !== waiting) {
      this.#abortSilentAdoption(token);
      return;
    }
    window.location.reload();
    this.#silentTarget = null;
  }

  #abortSilentAdoption(token: number): void {
    if (token !== this.#silentToken) return;
    this.#silentTarget = null;
    if (this.#reloadArmed) {
      this.#reloadArmed = false;
      removeRaw("session", RELOAD_GUARD);
    }
  }

  #getRegistration(): Promise<ServiceWorkerRegistration | null> {
    if (this.#registration) return Promise.resolve(this.#registration);
    if (this.#registrationPending) return this.#registrationPending;
    if (this.#registrationAttempts >= MAX_REGISTRATION_ATTEMPTS) return Promise.resolve(null);
    this.#registrationAttempts += 1;
    const generation = this.#generation;
    const pending = registerServiceWorker().then((reg) => {
      if (generation !== this.#generation) return null;
      this.#registrationPending = null;
      this.#registration = reg;
      return reg;
    });
    this.#registrationPending = pending;
    return pending;
  }

  #armReloadGuard(): void {
    this.#reloadArmed = true;
    writeRaw("session", RELOAD_GUARD, "1");
  }

  #evaluateReload(): void {
    if (!this.#reloadArmed) return;
    this.#reloadArmed = false;
    removeRaw("session", RELOAD_GUARD);
    this.#waiting = false;
    this.#waitingWorker = null;
    this.#waitingVersion = null;
    window.location.reload();
  }

  #resetDismissal(): void {
    this.#dismissalRecord = null;
    removeRaw("session", DISMISS_KEY);
  }

  dismiss(): void {
    if (this.#fallbackMode) {
      const fallbackRecord = this.#fallbackDismissalKey();
      this.#dismissalRecord = fallbackRecord;
      writeRaw("session", DISMISS_KEY, fallbackRecord);
      return;
    }
    if (!this.#waiting) return;
    const version = this.#waitingVersion;
    const record = version !== null ? `v:${version}` : DISMISS_UNKNOWN;
    this.#dismissalRecord = record;
    writeRaw("session", DISMISS_KEY, record);
  }

  apply(): void {
    const waiting = this.#registration?.waiting;
    if (waiting) {
      this.#armReloadGuard();
      this.#channel?.postMessage({ type: PREPARE_RELOAD });
      try {
        window.dispatchEvent(new CustomEvent(PREPARE_RELOAD_EVENT));
      } catch {}
      waiting.postMessage({ type: SKIP_WAITING });
      return;
    }
    if (!("serviceWorker" in navigator) && updated.current) window.location.reload();
  }

  dispose(): void {
    this.#silentToken++;
    if (this.#silentTarget !== null) {
      this.#silentTarget = null;
      if (this.#reloadArmed) {
        this.#reloadArmed = false;
        removeRaw("session", RELOAD_GUARD);
      }
    }
    for (const cleanup of this.#cleanups) cleanup();
    this.#cleanups = [];
    this.#stopRegistrationRetry();
    this.#fallbackCleanup?.();
    this.#fallbackCleanup = null;
    this.#channel = null;
    this.#generation += 1;
    this.#registration = null;
    this.#registrationPending = null;
    this.#registrationAttempts = 0;
    this.#lastUpdateCheckAt = null;
    this.#updateCheckInFlight = null;
    this.#versionFallbackWired = false;
    this.#fallbackMode = false;
    this.#checking = false;
    this.#waitingWorker = null;
    this.#waitingVersion = null;
    this.#controllerVersion = null;
    this.#waiting = false;
    this.#hydrated = false;
  }
}

export function createUpdate(): UpdateStore {
  return new UpdateStore();
}

export const update = createUpdate();
