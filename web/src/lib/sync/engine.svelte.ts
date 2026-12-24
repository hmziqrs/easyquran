import { browser } from "$app/env";

import { trailingDebounce, type Debounced } from "#lib/storage/index.js";

import { createOutbox, type Outbox } from "./outbox";
import {
  SyncPausedError,
  SyncRejectedError,
  SyncRetryAfterError,
  type SyncDomain,
  type SyncMutation,
  type SyncPhase,
  type SyncStatus,
} from "./types";

export type RegisteredSyncDomain = SyncDomain<unknown, unknown>;

export const SYNC_DRAIN_CHANNEL = "easyquran-sync";

export interface SyncDrainMessage {
  readonly domain: string;
  readonly ids: readonly string[];
}

// why: BroadcastChannel delivers to other channel instances in the same page, so the nonce filters self-originated drain notices.
export const SYNC_PAGE_NONCE: string =
  globalThis.crypto?.randomUUID?.() ?? `page-${Math.random().toString(36).slice(2)}`;

let drainChannel: BroadcastChannel | null = null;

function postSyncDrain(message: SyncDrainMessage): void {
  if (!browser) return;
  try {
    drainChannel ??= new BroadcastChannel(SYNC_DRAIN_CHANNEL);
    drainChannel.postMessage({ ...message, page: SYNC_PAGE_NONCE });
  } catch {}
}

const FLUSH_BATCH = 100;
const DEFAULT_FLUSH_DELAY_MS = 2_000;
const RETRY_BASE_MS = 2_000;
const RETRY_CAP_MS = 60_000;
const RETRY_JITTER_FRACTION = 0.25;
const ONLINE_POLL_MS = 5_000;
const PERIODIC_FLUSH_MS = 30_000;
const DEAD_LETTER_REJECTIONS = 5;
const POLL_LOCK = "easyquran-sync-poll";
const MAX_ROUNDS_PER_FLUSH = 50;

export function syncRetryDelayMs(failures: number): number {
  const bounded = Math.max(1, Math.min(failures, 6));
  return Math.min(RETRY_BASE_MS * 2 ** (bounded - 1), RETRY_CAP_MS);
}

function defaultOnline(): boolean {
  return browser ? navigator.onLine : false;
}

function messageOf(err: unknown): string {
  return err instanceof Error && err.message ? err.message : String(err);
}

type DrainOutcome = "drained" | "failed" | "paused";

interface Failure {
  readonly count: number;
  readonly error: string | null;
}

export interface SyncEngineOptions {
  readonly outbox?: Outbox;
  readonly domains?: RegisteredSyncDomain[];
  readonly online?: () => boolean;
  readonly flushDelayMs?: number;
  readonly publishDrain?: (message: SyncDrainMessage) => void;
}

export class SyncEngine {
  #outbox: Outbox;
  #domains: RegisteredSyncDomain[] = [];
  #isOnline: () => boolean;
  #flushDebounce: Debounced;
  #publishDrain: (message: SyncDrainMessage) => void;

  #phase = $state<SyncPhase>("idle");
  #pending = $state(0);
  #pendingByDomain = $state.raw<Readonly<Record<string, number>>>({});
  #lastSyncAt = $state<number | null>(null);
  #lastError = $state<string | null>(null);
  #deadLettered = $state(0);
  #storageDegraded = $state(false);

  #running: Promise<void> | null = null;
  #holdUntil = new Map<string, number>();
  #holdTimers = new Map<string, ReturnType<typeof setTimeout>>();
  #isPollLeader = true;
  #coalesced = false;
  #activeDomainFilter: string | undefined;
  #coalescedDomainFilter: string | undefined;
  #controllers = new Map<string, AbortController>();
  #failures = new Map<string, Failure>();
  #rejections = new Map<string, number>();
  #retryTimer: ReturnType<typeof setTimeout> | null = null;
  #started = false;
  #wasOnline = false;
  #teardownListeners: (() => void) | null = null;
  #listenersWanted = false;

  constructor(opts: SyncEngineOptions = {}) {
    this.#outbox = opts.outbox ?? createOutbox();
    this.#domains = [...(opts.domains ?? [])];
    this.#isOnline = opts.online ?? defaultOnline;
    this.#publishDrain = opts.publishDrain ?? postSyncDrain;
    this.#flushDebounce = trailingDebounce(() => {
      void this.flush();
    }, opts.flushDelayMs ?? DEFAULT_FLUSH_DELAY_MS);
  }

  get phase(): SyncPhase {
    return this.#phase;
  }
  get pending(): number {
    return this.#pending;
  }
  pendingFor(domain: string): number {
    return this.#pendingByDomain[domain] ?? 0;
  }
  get lastSyncAt(): number | null {
    return this.#lastSyncAt;
  }
  get lastError(): string | null {
    return this.#lastError;
  }
  setStorageDegraded(on: boolean): void {
    this.#storageDegraded = on;
  }

  get deadLettered(): number {
    return this.#deadLettered;
  }
  get status(): SyncStatus {
    return {
      phase: this.#phase,
      pending: this.#pending,
      lastSyncAt: this.#lastSyncAt,
      lastError: this.#lastError,
      degraded: this.#outbox.degraded || this.#storageDegraded,
      deadLettered: this.#deadLettered,
    };
  }

  register(domain: RegisteredSyncDomain): void {
    this.#controllers.get(domain.name)?.abort();
    const existing = this.#domains.findIndex((d) => d.name === domain.name);
    if (existing >= 0) {
      this.#domains[existing] = domain;
      this.#failures.delete(domain.name);
      this.#rejections.delete(domain.name);
      this.#releaseHold(domain.name);
    } else {
      this.#domains.push(domain);
    }
    if (this.#listenersWanted && !this.#started) this.start();
  }

  unregister(name: string): void {
    this.#controllers.get(name)?.abort();
    this.#domains = this.#domains.filter((domain) => domain.name !== name);
    this.#failures.delete(name);
    this.#rejections.delete(name);
    this.#releaseHold(name);
    if (this.#domains.length === 0) {
      this.#cancelRetry();
      this.#phase = "idle";
      this.#lastError = null;
      const wanted = this.#listenersWanted;
      this.#teardownListeners?.();
      this.#listenersWanted = wanted;
    }
  }

  async enqueue<P>(domain: string, payload: P): Promise<SyncMutation<P>> {
    const mutation = await this.#outbox.enqueue(domain, payload);
    this.#pending += 1;
    this.#pendingByDomain = {
      ...this.#pendingByDomain,
      [domain]: this.pendingFor(domain) + 1,
    };
    this.#flushDebounce.schedule();
    return mutation;
  }

  flush(domain?: string): Promise<void> {
    if (this.#running !== null) {
      this.#coalesced = true;
      if (domain !== this.#activeDomainFilter) this.#coalescedDomainFilter = undefined;
      return this.#running;
    }
    const run = this.#drain(domain);
    this.#running = run;
    const settle = (): void => {
      if (this.#running === run) this.#running = null;
    };
    void run.then(settle, settle);
    return run;
  }

  queued(domain: string): Promise<SyncMutation[]> {
    return this.#outbox.take(domain, Number.POSITIVE_INFINITY);
  }

  async hydrate(): Promise<void> {
    await this.#resyncPending();
  }

  async #resyncPending(): Promise<void> {
    try {
      const mutations = await this.#outbox.all();
      const counts: Record<string, number> = {};
      for (const mutation of mutations) counts[mutation.domain] = (counts[mutation.domain] ?? 0) + 1;
      this.#pending = mutations.length;
      this.#pendingByDomain = counts;
    } catch {}
  }

  start(): () => void {
    if (!browser || this.#started) return () => {};
    this.#started = true;
    this.#listenersWanted = true;
    this.#wasOnline = this.#isOnline();
    const teardowns: Array<() => void> = [];

    const onConnectivity = (): void => {
      const nowOnline = this.#isOnline();
      if (!this.#wasOnline && nowOnline) {
        this.#failures.clear();
        void this.flush();
      }
      this.#wasOnline = nowOnline;
    };

    const onlinePoll = setInterval(onConnectivity, ONLINE_POLL_MS);
    teardowns.push(() => clearInterval(onlinePoll));

    const periodic = setInterval(() => {
      if (!this.#isOnline() || !this.#isPollLeader) return;
      if (document.visibilityState !== "visible") return;
      void this.flush();
    }, PERIODIC_FLUSH_MS);
    teardowns.push(() => clearInterval(periodic));
    teardowns.push(this.#electPollLeader());

    const onVisibility = (): void => {
      if (document.visibilityState === "visible" && this.#isOnline()) void this.flush();
    };
    document.addEventListener("visibilitychange", onVisibility);
    teardowns.push(() => document.removeEventListener("visibilitychange", onVisibility));

    window.addEventListener("online", onConnectivity);
    window.addEventListener("offline", onConnectivity);
    teardowns.push(() => {
      window.removeEventListener("online", onConnectivity);
      window.removeEventListener("offline", onConnectivity);
    });

    if (this.#wasOnline && this.#hasRegisteredPending()) void this.flush();

    const teardown = (): void => {
      for (const stop of teardowns) stop();
      this.#flushDebounce.cancel();
      this.#cancelRetry();
      for (const name of this.#holdTimers.keys()) this.#releaseHold(name);
      this.#started = false;
      this.#listenersWanted = false;
      if (this.#teardownListeners === teardown) this.#teardownListeners = null;
    };
    this.#teardownListeners = teardown;
    return teardown;
  }

  #electPollLeader(): () => void {
    const locks: LockManager | null = "locks" in navigator ? navigator.locks : null;
    if (locks === null) return () => {};
    let campaign: AbortController | null = null;
    const resign = (): void => {
      campaign?.abort();
      campaign = null;
      this.#isPollLeader = false;
    };
    const run = (): void => {
      if (document.visibilityState !== "visible") {
        resign();
        return;
      }
      if (campaign !== null) return;
      const stop = new AbortController();
      campaign = stop;
      this.#isPollLeader = false;
      void locks
        .request(POLL_LOCK, { signal: stop.signal }, () => {
          if (stop.signal.aborted) return Promise.resolve();
          this.#isPollLeader = true;
          return new Promise<void>((resolve) => {
            stop.signal.addEventListener("abort", () => resolve(), { once: true });
          });
        })
        .catch(() => {
          if (!stop.signal.aborted) this.#isPollLeader = true;
        });
    };
    document.addEventListener("visibilitychange", run);
    run();
    return () => {
      document.removeEventListener("visibilitychange", run);
      resign();
      this.#isPollLeader = true;
    };
  }

  #hold(domain: string, seconds: number): void {
    this.#releaseHold(domain);
    this.#holdUntil.set(domain, Date.now() + seconds * 1000);
    const lapse = (): void => {
      this.#releaseHold(domain);
      void this.flush(domain);
    };
    this.#holdTimers.set(domain, setTimeout(lapse, seconds * 1000));
  }

  #releaseHold(domain: string): void {
    clearTimeout(this.#holdTimers.get(domain));
    this.#holdTimers.delete(domain);
    this.#holdUntil.delete(domain);
  }

  async #runRounds(
    domain: RegisteredSyncDomain,
    round: NonNullable<RegisteredSyncDomain["round"]>,
    signal: AbortSignal,
    isCurrent: () => boolean,
  ): Promise<DrainOutcome> {
    const hold = this.#holdUntil.get(domain.name) ?? 0;
    let pullOnly = Date.now() < hold;
    if (!pullOnly) this.#releaseHold(domain.name);
    for (let i = 0; i < MAX_ROUNDS_PER_FLUSH; i += 1) {
      if (!isCurrent()) return "paused";
      const step = await this.#runOneRound(domain, round, signal, isCurrent, pullOnly);
      if (step === "continue") continue;
      if (step === "switch-pull") {
        pullOnly = true;
        continue;
      }
      return step;
    }
    return "paused";
  }

  async #runOneRound(
    domain: RegisteredSyncDomain,
    round: NonNullable<RegisteredSyncDomain["round"]>,
    signal: AbortSignal,
    isCurrent: () => boolean,
    pullOnly: boolean,
  ): Promise<DrainOutcome | "continue" | "switch-pull"> {
    try {
      const result = await round(signal, { pullOnly });
      if (!isCurrent()) return "paused";
      this.#lastSyncAt = Date.now();
      this.#lastError = null;
      if (pullOnly) return result.more ? "continue" : "paused";
      return result.more ? "continue" : "drained";
    } catch (err) {
      if (!isCurrent() || err instanceof SyncPausedError) return "paused";
      if (err instanceof SyncRetryAfterError) {
        this.#hold(domain.name, err.seconds);
        return pullOnly ? "paused" : "switch-pull";
      }
      this.#lastError = messageOf(err);
      return "failed";
    }
  }

  async #drain(domainFilter: string | undefined): Promise<void> {
    let filter = domainFilter;
    do {
      this.#coalesced = false;
      this.#activeDomainFilter = filter;
      this.#coalescedDomainFilter = filter;
      await this.#flushPass(filter);
      await this.#resyncPending();
      filter = this.#coalescedDomainFilter;
    } while (this.#coalesced);
  }

  async #flushPass(domainFilter: string | undefined): Promise<void> {
    const targets = this.#targets(domainFilter);
    if (targets.length === 0) return;
    if (domainFilter === undefined) this.#cancelRetry();
    if (!this.#isOnline()) {
      this.#phase = "error";
      this.#lastError = "offline";
      for (const domain of targets) this.#noteFailure(domain.name, "offline");
      this.#scheduleRetry();
      return;
    }
    this.#phase = "syncing";
    let drainedAny = false;
    for (const domain of targets) {
      const outcome = await this.#drainDomain(domain);
      if (!this.#domains.includes(domain)) continue;
      if (outcome === "failed") {
        this.#noteFailure(domain.name, this.#lastError);
        continue;
      }
      this.#failures.delete(domain.name);
      if (outcome === "drained") drainedAny = true;
    }
    this.#settlePhase(drainedAny);
  }

  #noteFailure(domain: string, error: string | null): void {
    this.#failures.set(domain, { count: (this.#failures.get(domain)?.count ?? 0) + 1, error });
  }

  #settlePhase(drainedAny: boolean): void {
    const [failing] = this.#failures.values();
    if (failing !== undefined) {
      this.#phase = "error";
      this.#lastError = failing.error;
      this.#scheduleRetry();
      return;
    }
    this.#cancelRetry();
    if (drainedAny) this.#lastError = null;
    this.#phase = this.#lastError === null ? "idle" : "error";
  }

  #targets(domainFilter: string | undefined): RegisteredSyncDomain[] {
    if (domainFilter === undefined) return [...this.#domains];
    return this.#domains.filter((d) => d.name === domainFilter);
  }

  async #drainDomain(domain: RegisteredSyncDomain): Promise<DrainOutcome> {
    const controller = new AbortController();
    const isCurrent = (): boolean => !controller.signal.aborted && this.#domains.includes(domain);
    this.#controllers.set(domain.name, controller);
    try {
      if (domain.round !== undefined) {
        return await this.#runRounds(domain, domain.round.bind(domain), controller.signal, isCurrent);
      }
      return await this.#drainOutboxLoop(domain, controller.signal, isCurrent);
    } finally {
      if (this.#controllers.get(domain.name) === controller) this.#controllers.delete(domain.name);
    }
  }

  async #drainOutboxLoop(
    domain: RegisteredSyncDomain,
    signal: AbortSignal,
    isCurrent: () => boolean,
  ): Promise<DrainOutcome> {
    let pushedAny = false;
    for (;;) {
      const outcome = await this.#drainOneBatch(domain, signal, isCurrent, pushedAny);
      if (outcome !== "pushed") return outcome;
      pushedAny = true;
    }
  }

  async #drainOneBatch(
    domain: RegisteredSyncDomain,
    signal: AbortSignal,
    isCurrent: () => boolean,
    pushedAny: boolean,
  ): Promise<DrainOutcome | "pushed"> {
    if (!isCurrent()) return "paused";
    const batch = await this.#takeBatch(domain.name);
    if (batch === null) return "failed";
    const pullOnly = batch.length === 0;
    if (pullOnly && pushedAny) return "drained";
    if (!isCurrent()) return "paused";
    const synced = await this.#syncBatch(domain, batch, signal, isCurrent);
    if (synced.kind !== "ok") return synced.kind;
    if (!isCurrent()) return "paused";
    if (!(await this.#commitBatch(domain.name, batch, pullOnly, isCurrent))) {
      return isCurrent() ? "failed" : "paused";
    }
    if (!isCurrent()) return "paused";
    if (!pullOnly) this.#rejections.delete(domain.name);
    try {
      domain.applyServer(synced.state, batch);
    } catch (err) {
      this.#lastError = messageOf(err);
      return "failed";
    }
    return pullOnly ? "drained" : "pushed";
  }

  async #takeBatch(domainName: string): Promise<SyncMutation[] | null> {
    try {
      return await this.#outbox.take(domainName, FLUSH_BATCH);
    } catch (err) {
      this.#lastError = messageOf(err);
      return null;
    }
  }

  async #syncBatch(
    domain: RegisteredSyncDomain,
    batch: SyncMutation[],
    signal: AbortSignal,
    isCurrent: () => boolean,
  ): Promise<{ kind: "ok"; state: unknown } | { kind: "paused" | "failed" }> {
    try {
      const result = await domain.sync(batch, signal);
      return { kind: "ok", state: result.state };
    } catch (err) {
      if (!isCurrent() || err instanceof SyncPausedError) return { kind: "paused" };
      if (err instanceof SyncRejectedError && batch.length > 0) {
        const handled = await this.#recordRejection(domain.name, batch[0], err);
        if (handled) return { kind: "failed" };
      }
      this.#lastError = messageOf(err);
      return { kind: "failed" };
    }
  }

  async #recordRejection(domainName: string, poison: SyncMutation | undefined, err: unknown): Promise<boolean> {
    const rejections = (this.#rejections.get(domainName) ?? 0) + 1;
    if (rejections < DEAD_LETTER_REJECTIONS || poison === undefined) {
      this.#rejections.set(domainName, rejections);
      return false;
    }
    try {
      await this.#outbox.deadLetter(domainName, poison);
    } catch {
      this.#lastError = messageOf(err);
      return true;
    }
    this.#rejections.set(domainName, 0);
    this.#deadLettered += 1;
    this.#pending = Math.max(0, this.#pending - 1);
    this.#pendingByDomain = {
      ...this.#pendingByDomain,
      [domainName]: Math.max(0, this.pendingFor(domainName) - 1),
    };
    this.#lastError = `dead-lettered one server-rejected mutation (${domainName})`;
    return true;
  }

  async #commitBatch(
    domainName: string,
    batch: SyncMutation[],
    pullOnly: boolean,
    isCurrent: () => boolean,
  ): Promise<boolean> {
    try {
      if (!pullOnly) {
        const ids = batch.map((m) => m.id);
        await this.#outbox.remove(domainName, ids);
        this.#publishDrain({ domain: domainName, ids });
        this.#pending = Math.max(0, this.#pending - batch.length);
        this.#pendingByDomain = {
          ...this.#pendingByDomain,
          [domainName]: Math.max(0, this.pendingFor(domainName) - batch.length),
        };
      }
      if (!isCurrent()) return false;
      this.#lastSyncAt = Date.now();
      this.#lastError = null;
      return true;
    } catch (err) {
      this.#lastError = messageOf(err);
      return false;
    }
  }

  async clear(domain: string): Promise<void> {
    const removed = await this.#outbox.clear(domain);
    this.#pending = Math.max(0, this.#pending - removed);
    this.#pendingByDomain = {
      ...this.#pendingByDomain,
      [domain]: Math.max(0, this.pendingFor(domain) - removed),
    };
  }

  async reassignDomain(from: string, to: string): Promise<number> {
    const moved = await this.#outbox.reassign(from, to);
    await this.#resyncPending();
    return moved;
  }

  #scheduleRetry(): void {
    if (this.#retryTimer !== null || this.#domains.length === 0) return;
    let worst = 0;
    for (const { count } of this.#failures.values()) worst = Math.max(worst, count);
    const base = syncRetryDelayMs(Math.max(1, worst));
    const jitter = Math.round(base * RETRY_JITTER_FRACTION * Math.random());
    this.#retryTimer = setTimeout(() => {
      this.#retryTimer = null;
      void this.flush();
    }, base + jitter);
  }

  #hasRegisteredPending(): boolean {
    return this.#domains.some((domain) => this.pendingFor(domain.name) > 0);
  }

  #cancelRetry(): void {
    if (this.#retryTimer === null) return;
    clearTimeout(this.#retryTimer);
    this.#retryTimer = null;
  }
}

export function createSyncEngine(opts: SyncEngineOptions = {}): SyncEngine {
  return new SyncEngine(opts);
}
