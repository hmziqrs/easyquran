import { browser } from "$app/env";

import { accountIdsOnDevice } from "#lib/auth/account-traces.js";
import { authClient, type AuthRequestResult, type UnsafeRequestInit } from "#lib/auth/auth-client.js";
import { authState } from "#lib/auth/auth-state.svelte.js";
import { deviceIdFor } from "#lib/device/identity.js";
import type { JsonRecord, JsonValue } from "#lib/storage/decoders.js";
import {
  asArray,
  asNumber,
  asObject,
  asString,
  onPageHide,
  readJSON,
  trailingDebounce,
  tryWriteJSON,
} from "#lib/storage/index.js";
import { createClock, localClockStorage, type SyncClock } from "#lib/sync/clock.js";
import {
  registerDomain,
  syncEngine,
  unregisterDomain,
  SyncPausedError,
  type RegisteredSyncDomain,
  type RowRoundResult,
} from "#lib/sync/index.js";
import { canonicalJson, compareStamps } from "#lib/sync/merge.js";
import { SYNC_CLIENT, throwForFailure } from "#lib/sync/round-status.js";

import { readDeviceOwner, readDeviceView, writeDeviceOwner, writeDeviceView, type DeviceView } from "./device-view";

export const READING_BOOKMARK_KEY = "reading.bookmark";
const SYNC_PATH = "/preference/v1/sync";
const SYNC_PAGE = 200;
const LOCAL_OWNER = "local";
const STORE_VERSION = 1;
const CAPTURE_DEBOUNCE_MS = 1_000;

export interface PreferenceRow {
  readonly key: string;
  readonly value: JsonValue;
  readonly stamp: string | null;
  readonly dirty: boolean;
  readonly rejected: boolean;
  readonly accounts?: readonly number[];
}

export interface PreferenceSource {
  readonly signedInOnly?: boolean;
  read(): ReadonlyMap<string, JsonValue>;
  apply(values: ReadonlyMap<string, JsonValue>): void;
  defaults?(): ReadonlyMap<string, JsonValue>;
}

export interface PreferencesAuthLike {
  unsafeRequest<T>(path: string, init: UnsafeRequestInit): Promise<AuthRequestResult<T>>;
}

export interface PreferencesStateLike {
  readonly authenticated: boolean;
  readonly user: { readonly id: number } | null;
  readonly unknown?: boolean;
  readonly sessionHint?: { readonly userId: number | null } | null;
  notifySessionLost?(): void;
}

export interface PreferencesDeps {
  readonly engine?: {
    flush(domain?: string): Promise<void>;
    start(): () => void;
    setStorageDegraded?(on: boolean): void;
  };
  readonly auth?: PreferencesAuthLike;
  readonly state?: PreferencesStateLike;
  readonly register?: (domain: RegisteredSyncDomain) => void;
  readonly unregister?: (name: string) => void;
}

interface RoundRow {
  readonly key: string;
  readonly value: JsonValue;
  readonly stamp: string | null;
}

interface RoundResult {
  readonly id: string;
  readonly status: string;
  readonly stamp: string | null;
}

function decodeAccounts(raw: unknown): readonly number[] | undefined {
  if (!Array.isArray(raw)) return undefined;
  return asArray(raw, (id) => asNumber(id, 1, Number.MAX_SAFE_INTEGER));
}

function decodeRow(raw: unknown): PreferenceRow | undefined {
  const obj = asObject(raw);
  const key = asString(obj?.key);
  if (obj === undefined || key === undefined) return undefined;
  const accounts = decodeAccounts(obj.accounts);
  return {
    key,
    value: obj.value ?? null,
    stamp: asString(obj.stamp) ?? null,
    dirty: obj.dirty === true,
    rejected: obj.rejected === true,
    ...(accounts !== undefined && { accounts }),
  };
}

function markUnprovenBookmark(row: PreferenceRow): PreferenceRow {
  if (row.key !== READING_BOOKMARK_KEY || row.accounts !== undefined) return row;
  return { ...row, accounts: accountIdsOnDevice() };
}

function decodeResult(raw: unknown): RoundResult | undefined {
  const obj = asObject(raw);
  const id = asString(obj?.id);
  const status = asString(obj?.status);
  if (id === undefined || status === undefined) return undefined;
  return { id, status, stamp: asString(asObject(obj?.stamps)?.row) ?? null };
}

function storageKey(owner: string): string {
  return `easyquran.preferences.${owner}`;
}

function sameValue(a: JsonValue, b: JsonValue): boolean {
  return canonicalJson(a) === canonicalJson(b);
}

export class PreferencesStore {
  readonly #engine: NonNullable<PreferencesDeps["engine"]>;
  readonly #auth: PreferencesAuthLike;
  readonly #state: PreferencesStateLike;
  readonly #register: (domain: RegisteredSyncDomain) => void;
  readonly #unregister: (name: string) => void;

  #rows = $state.raw<ReadonlyMap<string, PreferenceRow>>(new Map());
  #owner = LOCAL_OWNER;
  #since = 0;
  #epoch: string | null = null;
  #baselined = false;
  #clock: SyncClock | null = null;
  #hydrated = false;
  #registered: string | null = null;
  #sources: PreferenceSource[] = [];
  #applying = false;
  #echoes = new Map<string, string>();
  #capture = trailingDebounce(() => this.capture(), CAPTURE_DEBOUNCE_MS);

  constructor(deps: PreferencesDeps = {}) {
    this.#engine = deps.engine ?? syncEngine;
    this.#auth = deps.auth ?? authClient;
    this.#state = deps.state ?? authState;
    this.#register = deps.register ?? registerDomain;
    this.#unregister = deps.unregister ?? unregisterDomain;
  }

  addSource(source: PreferenceSource): void {
    this.#sources.push(source);
  }

  noteChanged(): void {
    if (this.#applying || this.#accountId() === null) return;
    this.#capture.schedule();
  }

  now(): number {
    return this.#clock?.now() ?? Date.now();
  }

  get(key: string): JsonValue {
    return this.#rows.get(key)?.value ?? null;
  }

  set(key: string, value: JsonValue): void {
    this.#put(key, value);
    this.#afterWrite();
  }

  get unsyncedCount(): number {
    if (this.#accountId() === null) return 0;
    return [...this.#rows.values()].filter((row) => row.dirty && !row.rejected).length;
  }

  onAuthTransition(): void {
    if (!browser) return;
    const next = this.#resolveOwner();
    if (next === this.#owner) this.#showDeviceView();
    else {
      this.capturePending();
      this.#load(next);
      this.#showDeviceView();
      this.#applyStored();
    }
    this.#bind();
  }

  capturePending(): void {
    if (!this.#capture.pending) return;
    this.#capture.cancel();
    const sessionEnded = this.#resolveOwner() === LOCAL_OWNER;
    if (this.#captureRows(sessionEnded)) this.#persist();
  }

  hydrate(): void {
    if (!browser || this.#hydrated) return;
    this.#hydrated = true;
    this.#load(this.#resolveOwner());
    this.#showDeviceView();
    this.#applyStored();
    this.#bind();
    window.addEventListener("storage", (event) => {
      if (event.key !== storageKey(this.#owner)) return;
      if (this.#owner === LOCAL_OWNER) this.#load(LOCAL_OWNER);
      else this.#mergeStored();
    });
    onPageHide(() => this.capturePending());
  }

  dirtyRows(): readonly RoundRow[] {
    return [...this.#rows.values()]
      .filter((row) => row.dirty && !row.rejected)
      .slice(0, SYNC_PAGE)
      .map(({ key, value, stamp }) => ({ key, value, stamp }));
  }

  capture(): void {
    if (this.#captureRows()) this.#afterWrite();
  }

  applyRound(raw: JsonValue, sent: readonly RoundRow[]): RowRoundResult {
    const obj = asObject(raw);
    if (obj === undefined || !Array.isArray(obj.preferences)) {
      throw new Error("preference sync returned an unreadable round");
    }
    const serverTime = asNumber(obj.serverTime, 0, Number.MAX_SAFE_INTEGER);
    if (serverTime !== undefined) this.#clock?.onServerTime(serverTime);
    const rows = this.#applyIncoming(obj, sent);
    const { restored, more } = this.#advanceCursor(obj, rows);
    this.#rows = rows;
    this.#persist();
    this.#applyToSources(this.#incomingValues(obj, rows));
    if (!more && !restored && !this.#baselined) {
      this.#baselined = true;
      this.capture();
    }
    const progressed = sent.length >= SYNC_PAGE && this.dirtyRows().length > 0;
    return { more: more || restored || progressed };
  }

  #applyIncoming(obj: JsonRecord, sent: readonly RoundRow[]): Map<string, PreferenceRow> {
    const rows = new Map(this.#rows);
    const sentByKey = new Map(sent.map((row) => [row.key, row]));
    for (const result of asArray(obj.results, decodeResult)) {
      this.#applyResult(result, sentByKey.get(result.id), rows);
    }
    for (const incoming of asArray(obj.preferences, decodeRow)) {
      this.#clock?.observe(incoming.stamp);
      const mine = rows.get(incoming.key);
      if (mine !== undefined && compareStamps(mine.stamp, incoming.stamp) >= 0) continue;
      rows.set(incoming.key, { ...incoming, dirty: false, rejected: false });
    }
    return rows;
  }

  #incomingValues(obj: JsonRecord, rows: Map<string, PreferenceRow>): Map<string, JsonValue> {
    const arrived = new Map<string, JsonValue>();
    for (const incoming of asArray(obj.preferences, decodeRow)) {
      const current = rows.get(incoming.key);
      if (current !== undefined && compareStamps(current.stamp, incoming.stamp) === 0) {
        arrived.set(incoming.key, incoming.value);
      }
    }
    return arrived;
  }

  #advanceCursor(obj: JsonRecord, rows: Map<string, PreferenceRow>): { restored: boolean; more: boolean } {
    const latest = asNumber(obj.latestRev, 0, Number.MAX_SAFE_INTEGER) ?? 0;
    const epoch = asString(obj.syncEpoch) ?? null;
    const restored = (this.#epoch !== null && epoch !== this.#epoch) || this.#since > latest;
    if (restored) this.#markAllDirty(rows);
    const more = obj.more === true;
    this.#since = restored ? 0 : (asNumber(obj.rev, 0, Number.MAX_SAFE_INTEGER) ?? this.#since);
    this.#epoch = epoch ?? this.#epoch;
    return { restored, more };
  }

  #markAllDirty(rows: Map<string, PreferenceRow>): void {
    for (const [key, row] of rows) rows.set(key, { ...row, dirty: row.stamp !== null });
  }

  #applyResult(result: RoundResult, sent: RoundRow | undefined, rows: Map<string, PreferenceRow>): void {
    const mine = rows.get(result.id);
    if (mine === undefined || sent === undefined || mine.stamp !== sent.stamp) return;
    if (result.status === "rejected") {
      rows.set(result.id, { ...mine, rejected: true });
      return;
    }
    if (result.status === "capped") return;
    const lower = result.stamp !== null && mine.stamp !== null && result.stamp < mine.stamp;
    rows.set(result.id, { ...mine, stamp: lower ? result.stamp : mine.stamp, dirty: false });
  }

  #captureRows(sessionEnded = false): boolean {
    if (this.#accountId() === null || !this.#baselined) return false;
    if (!sessionEnded && this.#resolveOwner() !== this.#owner) return false;
    let changed = false;
    for (const source of this.#liveSources()) {
      const defaults = source.defaults?.();
      for (const [key, value] of source.read()) {
        if (this.#isEcho(key, value)) continue;
        const row = this.#rows.get(key);
        const held = row === undefined ? defaults?.get(key) : row.value;
        if (held !== undefined && sameValue(held, value)) continue;
        this.#put(key, value);
        changed = true;
      }
    }
    return changed;
  }

  #liveSources(): readonly PreferenceSource[] {
    const accountId = this.#accountId();
    const signedIn = accountId !== null && accountId === this.#signedInId();
    const shown = readDeviceOwner();
    const showsOwner = shown === null || shown === this.#owner;
    return this.#sources.filter((source) => (source.signedInOnly === true ? signedIn : showsOwner));
  }

  #deviceSources(): readonly PreferenceSource[] {
    return this.#sources.filter((source) => source.signedInOnly !== true);
  }

  #showDeviceView(): void {
    const target = this.#deviceTarget();
    const shown = readDeviceOwner();
    if (target === null || shown === target) return;
    if (shown === null) {
      writeDeviceOwner(target);
      return;
    }
    if (shown === LOCAL_OWNER || accountIdsOnDevice().includes(Number(shown))) {
      writeDeviceView(shown, new Map(this.#deviceSources().flatMap((source) => [...source.read()])));
    }
    const view = readDeviceView(target) ?? this.#viewWithoutHistory(shown, target);
    writeDeviceOwner(target);
    if (view !== null) this.#applyToSources(view);
  }

  #viewWithoutHistory(shown: string, target: string): DeviceView | null {
    const defaults = (): DeviceView =>
      new Map(this.#deviceSources().flatMap((source) => [...(source.defaults?.() ?? [])]));
    if (target !== LOCAL_OWNER && this.#baselined) return defaults();
    if (shown === LOCAL_OWNER) return null;
    return readDeviceView(LOCAL_OWNER) ?? defaults();
  }

  #deviceTarget(): string | null {
    const signedIn = this.#signedInId();
    if (signedIn !== null) return String(signedIn);
    const hint = this.#state.unknown === true ? (this.#state.sessionHint ?? null) : null;
    if (hint === null) return LOCAL_OWNER;
    return hint.userId === null ? null : String(hint.userId);
  }

  #applyStored(): void {
    this.#applyToSources(new Map([...this.#rows.values()].map((row) => [row.key, row.value])));
  }

  #applyToSources(values: ReadonlyMap<string, JsonValue>): void {
    if (values.size === 0) return;
    const sources = this.#liveSources();
    this.#applying = true;
    try {
      for (const source of sources) source.apply(values);
    } finally {
      this.#applying = false;
    }
    this.#rememberEchoes(values, sources);
  }

  #rememberEchoes(values: ReadonlyMap<string, JsonValue>, sources: readonly PreferenceSource[]): void {
    for (const source of sources) {
      for (const [key, live] of source.read()) {
        const incoming = values.get(key);
        if (incoming === undefined) continue;
        if (sameValue(incoming, live)) this.#echoes.delete(key);
        else this.#echoes.set(key, canonicalJson(live));
      }
    }
  }

  #isEcho(key: string, value: JsonValue): boolean {
    const echo = this.#echoes.get(key);
    if (echo === undefined) return false;
    if (echo === canonicalJson(value)) return true;
    this.#echoes.delete(key);
    return false;
  }

  #put(key: string, value: JsonValue): void {
    const account = this.#accountId() !== null;
    this.#clock?.observe(this.#rows.get(key)?.stamp ?? null);
    const row: PreferenceRow = {
      key,
      value,
      stamp: account ? (this.#clock?.stamp() ?? null) : null,
      dirty: account,
      rejected: false,
      ...(!account && { accounts: this.#state.unknown === true ? accountIdsOnDevice() : [] }),
    };
    this.#rows = new Map(this.#rows).set(key, row);
  }

  #afterWrite(): void {
    this.#persist();
    const accountId = this.#accountId();
    if (accountId === null || this.#registered === null) return;
    void this.#engine.flush(this.#registered).catch(() => undefined);
  }

  #persist(): void {
    if (!browser) return;
    const landed = tryWriteJSON(storageKey(this.#owner), {
      v: STORE_VERSION,
      rows: [...this.#rows.values()],
      since: this.#since,
      epoch: this.#epoch,
      baselined: this.#baselined,
    });
    this.#engine.setStorageDegraded?.(!landed);
  }

  #load(owner: string): void {
    this.#unregisterCurrent();
    this.#echoes.clear();
    this.#owner = owner;
    this.#clock = owner === LOCAL_OWNER ? null : createClock(deviceIdFor(owner), localClockStorage(owner));
    const stored = asObject(readJSON(storageKey(owner)));
    const decoded = asArray(stored?.rows, decodeRow);
    const rows = owner === LOCAL_OWNER ? decoded.map((row) => markUnprovenBookmark(row)) : decoded;
    this.#rows = new Map(rows.map((row) => [row.key, row]));
    this.#since = asNumber(stored?.since, 0, Number.MAX_SAFE_INTEGER) ?? 0;
    this.#epoch = asString(stored?.epoch) ?? null;
    this.#baselined = stored?.baselined === true;
    if (rows.some((row, index) => row !== decoded[index])) this.#persist();
  }

  #mergeStored(): void {
    const stored = asObject(readJSON(storageKey(this.#owner)));
    if (stored === undefined) return;
    const rows = new Map(this.#rows);
    const updated = new Map<string, JsonValue>();
    for (const incoming of asArray(stored.rows, decodeRow)) {
      this.#clock?.observe(incoming.stamp);
      const mine = rows.get(incoming.key);
      if (mine !== undefined && compareStamps(mine.stamp, incoming.stamp) >= 0) continue;
      rows.set(incoming.key, incoming);
      updated.set(incoming.key, incoming.value);
    }
    this.#rows = rows;
    const epoch = asString(stored.epoch) ?? null;
    if (epoch !== null && this.#epoch !== null && epoch !== this.#epoch) {
      this.#markAllDirty(rows);
      this.#since = 0;
      this.#epoch = epoch;
    } else {
      const since = asNumber(stored.since, 0, Number.MAX_SAFE_INTEGER) ?? 0;
      this.#since = this.#since === 0 ? 0 : Math.max(this.#since, since);
      this.#epoch = this.#epoch ?? epoch;
    }
    if (stored.baselined === true) this.#baselined = true;
    this.#applyToSources(updated);
  }

  #absorbLocalBookmark(accountId: number): void {
    const local = asArray(asObject(readJSON(storageKey(LOCAL_OWNER)))?.rows, decodeRow);
    const marked = local.map((row) => markUnprovenBookmark(row));
    const bookmark = marked.find((row) => row.key === READING_BOOKMARK_KEY);
    if (bookmark === undefined || bookmark.value === null) return;
    const { accounts = [], ...held } = bookmark;
    if (accounts.some((id) => id !== accountId)) {
      tryWriteJSON(storageKey(LOCAL_OWNER), { v: STORE_VERSION, rows: marked });
      return;
    }
    const setAt = asNumber(asObject(bookmark.value)?.setAt, 0, Number.MAX_SAFE_INTEGER) ?? 0;
    const row: PreferenceRow = {
      ...held,
      stamp: this.#clock?.stampAt(setAt) ?? null,
      dirty: true,
    };
    const mine = this.#rows.get(READING_BOOKMARK_KEY);
    if (mine === undefined || compareStamps(mine.stamp, row.stamp) < 0) {
      this.#rows = new Map(this.#rows).set(READING_BOOKMARK_KEY, row);
    }
    tryWriteJSON(storageKey(LOCAL_OWNER), { v: STORE_VERSION, rows: [] });
    this.#persist();
  }

  #signedInId(): number | null {
    return this.#state.authenticated && this.#state.user !== null ? this.#state.user.id : null;
  }

  #resolveOwner(): string {
    const hinted = this.#state.unknown === true ? (this.#state.sessionHint?.userId ?? null) : null;
    const id = this.#signedInId() ?? hinted;
    return id === null ? LOCAL_OWNER : String(id);
  }

  #bind(): void {
    const accountId = this.#accountId();
    if (accountId === null || accountId !== this.#signedInId()) {
      this.#unregisterCurrent();
      return;
    }
    if (this.#registered !== null) return;
    this.#capture.flush();
    this.#absorbLocalBookmark(accountId);
    this.#applyStored();
    this.#registerFor(accountId);
  }

  #accountId(): number | null {
    if (this.#owner === LOCAL_OWNER) return null;
    const id = Number(this.#owner);
    return Number.isSafeInteger(id) && id > 0 ? id : null;
  }

  #unregisterCurrent(): void {
    if (this.#registered === null) return;
    this.#unregister(this.#registered);
    this.#registered = null;
  }

  #registerFor(ownerId: number): void {
    const name = `preferences.user:${ownerId}`;
    this.#registered = name;
    const isCurrent = (): boolean =>
      this.#registered === name && this.#accountId() === ownerId && this.#signedInId() === ownerId;
    this.#register({
      name,
      sync: () => Promise.reject(new Error("preferences sync through rounds, not the outbox")),
      applyServer: () => undefined,
      round: async (signal, options) => {
        if (!isCurrent() || signal?.aborted) throw new SyncPausedError("preference sync paused");
        const sent = options?.pullOnly === true ? [] : this.dirtyRows();
        const res = await this.#auth.unsafeRequest<JsonValue>(SYNC_PATH, {
          method: "POST",
          body: { expectedUserId: ownerId, client: SYNC_CLIENT, since: this.#since, mutations: sent },
          signal,
        });
        if (!isCurrent()) throw new SyncPausedError("preference sync paused");
        if (!res.ok) {
          throwForFailure("preference sync", res, {
            mismatchMessage: "Preference sync account changed",
            onAccountMismatch: () => {
              if (!isCurrent()) return;
              this.#unregisterCurrent();
              this.#state.notifySessionLost?.();
            },
          });
        }
        return this.applyRound(res.data, sent);
      },
    });
    this.#engine.start();
    void this.#engine.flush(name).catch(() => undefined);
  }
}

export const preferences: PreferencesStore = new PreferencesStore();
