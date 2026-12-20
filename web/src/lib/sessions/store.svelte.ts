import { browser } from "$app/env";

import { authClient } from "#lib/auth/auth-client.js";
import { authState } from "#lib/auth/auth-state.svelte.js";
import { hizbRange } from "#lib/data/mushaf-divisions.js";
import { peekQuranData } from "#lib/data/quran-data-client.js";
import { RangeKind } from "#lib/data/quran-data.js";
import { deviceIdFor } from "#lib/device/identity.js";
import {
  asObject,
  asString,
  onPageHide,
  readJSON,
  readRaw,
  removeJSON,
  trailingDebounce,
  tryWriteJSON,
  writeRaw,
} from "#lib/storage/index.js";
import { createClock, localClockStorage, type SyncClock } from "#lib/sync/clock.js";
import { isUuidV7, newEntityId, uuidV7FromLegacy } from "#lib/sync/ids.js";
import { registerDomain, unregisterDomain, syncEngine, type RegisteredSyncDomain } from "#lib/sync/index.js";
import { compareStamps, mergeThread, roundRatio, type JsonObject } from "#lib/sync/merge.js";
import { mergedDirty } from "#lib/sync/round-status.js";

import { deviceKind } from "./device";
import { createSessionsDomain, sessionsDomainFor, type SessionsAuthLike, type SessionsAuthStateLike } from "./domain";
import { cameFromReader, consumeEntry, markEntry, type EntryIntent } from "./entry";
import {
  LOCAL_THREAD_CAP,
  byNewest,
  compareVerse,
  decodeArchivePage,
  decodeEnvelope,
  decodeThread,
  emptyEnvelope,
  isNewerStore,
  isOpen,
  parseVerseKey,
  type EndReason,
  type ReadingThread,
  type RowResult,
  type SessionOrigin,
  type SessionRound,
  type SessionWireRow,
  type ProgressBySurah,
  type SessionsEnvelope,
  type SurahProgress,
  type ThreadStamps,
  type ThreadTombstone,
} from "./schema";

export interface HistoryClear {
  readonly owner: string;
  readonly threads: readonly ReadingThread[];
}

export interface SessionsEngineLike {
  flush(domain?: string): Promise<void>;
  start(): () => void;
  setStorageDegraded?(on: boolean): void;
}

export interface SessionsStoreDeps {
  readonly engine?: SessionsEngineLike;
  readonly auth?: SessionsAuthLike & {
    get<T>(path: string): Promise<{ ok: boolean; data?: T | null }>;
  };
  readonly state?: SessionsAuthStateLike & { notifySessionLost?(): void };
  readonly register?: (domain: RegisteredSyncDomain) => void;
  readonly unregister?: (name: string) => void;
}

export interface ReaderTarget {
  readonly scope: string;
  readonly surah: number;
  readonly ayah: number;
  readonly exact: boolean;
  readonly boundEnd?: string | null;
  readonly sourceId: string | null;
}

export interface EnterResult {
  readonly thread: ReadingThread;
  readonly resumed: boolean;
}

export interface ArchiveView {
  readonly items: readonly ReadingThread[];
  readonly next: string | null;
  readonly loading: boolean;
  readonly loaded: boolean;
}

const LOCAL_OWNER = "local";
const TAB_KEY = "easyquran.session.tab";
const SYNC_PAGE = 200;
const IDLE_ACCOUNT_MS = 180 * 24 * 60 * 60 * 1000;
const PUSH_DEBOUNCE_MS = 4000;
const PERSIST_DEBOUNCE_MS = 400;
const ARCHIVE_PAGE = 20;
const MAX_ARCHIVE_PAGES = 500;

function restoreStamp(tombstone: ReadingThread | undefined): string {
  const after = tombstone === undefined ? 0 : Date.parse(tombstone.updatedAt) + 1;
  return new Date(Math.max(Date.now(), after)).toISOString();
}

function keyFor(owner: string): string {
  return `easyquran.sessions.${owner}`;
}

function nowIso(): string {
  return new Date().toISOString();
}

function registersOf(thread: ReadingThread): JsonObject {
  return {
    id: thread.id,
    identity: {
      stamp: thread.identityStamp,
      value: {
        origin: thread.origin,
        originRef: thread.originRef,
        scope: thread.scope,
        boundEnd: thread.boundEnd,
        startedAt: thread.startedAt,
      },
    },
    cursor: {
      stamp: thread.cursorStamp,
      value: {
        surah: thread.surah,
        ayah: thread.ayah,
        localPage: thread.localPage,
        ratio: thread.ratio,
        sourceId: thread.sourceId,
        device: thread.device,
        deviceId: thread.deviceId,
      },
    },
    lifecycle: {
      stamp: thread.lifecycleStamp,
      value: { state: thread.state, endedAt: thread.endedAt, endReason: thread.endReason },
    },
  };
}

function stampsOf(row: ThreadStamps): readonly (string | null)[] {
  return [row.identityStamp, row.cursorStamp, row.lifecycleStamp];
}

function mergeRow(a: ReadingThread, b: ReadingThread): ReadingThread {
  if (a.cursorStamp === null && b.cursorStamp === null) return b.updatedAt > a.updatedAt ? b : a;
  const merged = decodeMerged(mergeThread(registersOf(a), registersOf(b)));
  const dirty = mergedDirty({ dirty: a.dirty, stamps: stampsOf(a) }, { dirty: b.dirty, stamps: stampsOf(b) }, [
    merged.identityStamp ?? null,
    merged.cursorStamp ?? null,
    merged.lifecycleStamp ?? null,
  ]);
  return {
    ...a,
    ...merged,
    updatedAt: a.updatedAt > b.updatedAt ? a.updatedAt : b.updatedAt,
    dirty,
    rejected: a.rejected && b.rejected,
    extras: { ...a.extras, ...b.extras },
  };
}

function decodeMerged(merged: JsonObject): Partial<ReadingThread> {
  const stampOf = (name: string): string | null => asString(asObject(merged[name])?.stamp) ?? null;
  const fields = (name: string): JsonObject => asObject(asObject(merged[name])?.value) ?? {};
  const row = decodeThread({
    id: merged.id,
    ...fields("identity"),
    ...fields("cursor"),
    ...fields("lifecycle"),
    updatedAt: "1970-01-01T00:00:00.000Z",
    identityStamp: stampOf("identity"),
    cursorStamp: stampOf("cursor"),
    lifecycleStamp: stampOf("lifecycle"),
  });
  if (row === null) return {};
  const { updatedAt: _updatedAt, dirty: _dirty, rejected: _rejected, extras: _extras, ...rest } = row;
  void _updatedAt;
  void _dirty;
  void _rejected;
  void _extras;
  return rest;
}

function mergeThreads(
  a: readonly ReadingThread[],
  b: readonly ReadingThread[],
  now: number = Date.now(),
): ReadingThread[] {
  const byId = new Map<string, ReadingThread>();
  for (const row of [...a, ...b]) {
    const prev = byId.get(row.id);
    byId.set(row.id, prev === undefined ? row : mergeRow(prev, row));
  }
  const all = [...byId.values()].sort(byNewest);
  const pinned = all.filter((t) => t.dirty || isOpen(t, now));
  const rest = all.filter((t) => !t.dirty && !isOpen(t, now));
  return [...pinned, ...rest].slice(0, Math.max(LOCAL_THREAD_CAP, pinned.length)).sort(byNewest);
}

function mergeProgress(a: ProgressBySurah, b: ProgressBySurah): ProgressBySurah {
  const out = { ...a };
  for (const [key, row] of Object.entries(b)) {
    const surah = Number(key);
    const prev = out[surah];
    if (prev === undefined || row.furthestAyah > prev.furthestAyah) out[surah] = row;
    else if (row.dirty === true && row.furthestAyah === prev.furthestAyah && prev.dirty !== true) {
      out[surah] = row;
    }
  }
  return out;
}

function hasCursorMoved(thread: ReadingThread, prev: ReadingThread | undefined): boolean {
  if (prev === undefined) return true;
  return (
    prev.surah !== thread.surah ||
    prev.ayah !== thread.ayah ||
    prev.localPage !== thread.localPage ||
    prev.ratio !== thread.ratio ||
    prev.sourceId !== thread.sourceId ||
    prev.device !== thread.device
  );
}

function wireOf(thread: ReadingThread): SessionWireRow {
  const { dirty: _dirty, rejected: _rejected, deviceName: _deviceName, extras, ...row } = thread;
  void _dirty;
  void _rejected;
  void _deviceName;
  return { kind: "session.upsert", ...extras, ...row };
}

function boundFromScope(scope: string): string | null {
  const match = /^range:\d{1,3}:\d{1,3}-(\d{1,3}:\d{1,3})$/u.exec(scope);
  return match?.[1] ?? null;
}

function rangeStart(scope: string): { surah: number; ayah: number } | null {
  const match = /^range:(\d{1,3}:\d{1,3})-/u.exec(scope);
  return match?.[1] !== undefined ? parseVerseKey(match[1]) : null;
}

function scopeStart(scope: string): { surah: number; ayah: number } | null {
  const range = rangeStart(scope);
  if (range !== null) return range;
  const [kind, ref] = scope.split(":");
  const n = Number(ref);
  if (!Number.isSafeInteger(n) || n < 1) return null;
  if (kind === "surah") return n <= 114 ? { surah: n, ayah: 1 } : null;
  const data = peekQuranData();
  if (data === undefined) return null;
  let first: string | undefined;
  if (kind === "page") first = data.rangeByIndex(RangeKind.Page, n)?.first;
  else if (kind === "juz") first = data.rangeByIndex(RangeKind.Juz, n)?.first;
  else if (kind === "hizb") first = hizbRange(data, n)?.first;
  return first === undefined ? null : parseVerseKey(first);
}

function parseTabRecord(raw: string | null) {
  if (raw === null || raw.length === 0) return undefined;
  try {
    return asObject(JSON.parse(raw));
  } catch {
    return undefined;
  }
}

function originOf(intent: EntryIntent | null): SessionOrigin {
  if (intent === null || intent.origin === "resume") return "link";
  return intent.origin;
}

export class SessionsStore {
  #owner = LOCAL_OWNER;
  #hydrated = false;
  #env = $state.raw<SessionsEnvelope>(emptyEnvelope());
  #draft = $state.raw<ReadingThread | null>(null);
  #tabId = $state<string | null>(null);
  #tabScope: string | null = null;
  #offer = $state<string | null>(null);
  #archive = $state.raw<ArchiveView>({ items: [], next: null, loading: false, loaded: false });
  #rejected = $state(0);
  #capped = $state(0);
  #updateRequired = $state(false);
  #storageFailed = $state(false);
  #futureStore = false;
  #clock: SyncClock | null = null;
  #fullPullSeen: Set<string> | null = null;
  #cappedIds = new Set<string>();
  #registered: string | null = null;
  #device = deviceKind();
  #deviceId: string | null = null;

  readonly #engine: SessionsEngineLike;
  readonly #auth: NonNullable<SessionsStoreDeps["auth"]>;
  readonly #state: SessionsAuthStateLike & { notifySessionLost?(): void };
  readonly #register: (domain: RegisteredSyncDomain) => void;
  readonly #unregister: (name: string) => void;

  #persist = trailingDebounce(() => this.#writeNow(), PERSIST_DEBOUNCE_MS);
  #schedulePush = trailingDebounce(() => this.#push(), PUSH_DEBOUNCE_MS);

  constructor(deps: SessionsStoreDeps = {}) {
    this.#engine = deps.engine ?? syncEngine;
    this.#auth = deps.auth ?? authClient;
    this.#state = deps.state ?? authState;
    this.#register = deps.register ?? registerDomain;
    this.#unregister = deps.unregister ?? unregisterDomain;
    if (browser) this.#ensureHydrated();
  }

  get deviceId(): string | null {
    return this.#deviceId;
  }

  get open(): readonly ReadingThread[] {
    const now = this.#now();
    return this.#env.threads.filter((t) => isOpen(t, now));
  }

  get all(): readonly ReadingThread[] {
    return this.#env.threads;
  }

  get latest(): ReadingThread | null {
    return this.open[0] ?? null;
  }

  get current(): ReadingThread | null {
    const id = this.#tabId;
    if (id === null) return null;
    const draft = this.#draft;
    if (draft !== null && draft.id === id) return draft;
    return this.#env.threads.find((t) => t.id === id) ?? null;
  }

  get offer(): string | null {
    return this.#offer;
  }

  get archive(): ArchiveView {
    return this.#archive;
  }

  get rejectedCount(): number {
    return this.#rejected;
  }

  get cappedCount(): number {
    return this.#capped;
  }

  get updateRequired(): boolean {
    return this.#updateRequired;
  }

  get storageFailed(): boolean {
    return this.#storageFailed;
  }

  furthestIn(surah: number): number | null {
    return this.#env.progress[surah]?.furthestAyah ?? null;
  }

  #resumeFromIntent(intent: EntryIntent | null, target: ReaderTarget): EnterResult | null {
    if (intent?.origin !== "resume" || intent.threadId === undefined) return null;
    const thread = this.#find(intent.threadId);
    if (thread === undefined) return null;
    const reopened = thread.endedAt === null ? thread : this.#reopen(thread);
    this.#setTab(reopened.id, target.scope);
    return { thread: reopened, resumed: false };
  }

  #keepCurrentTab(intent: EntryIntent | null, target: ReaderTarget): EnterResult | null {
    const tab = this.current;
    const tabAlive = tab !== null && (tab === this.#draft || isOpen(tab, this.#now()));
    if (intent !== null || tab === null || !tabAlive) return null;
    if (this.#tabScope !== target.scope && !cameFromReader()) return null;
    this.#setTab(tab.id, target.scope);
    return { thread: tab, resumed: false };
  }

  #resumeOpenInScope(
    origin: ReadingThread["origin"],
    scope: string,
    exact: boolean,
    target: ReaderTarget,
  ): EnterResult | null {
    if (exact || origin === "card" || origin === "snippet") return null;
    const existing = this.#openInScope(scope, target.surah);
    if (existing === undefined) return null;
    this.#setTab(existing.id, target.scope);
    const atStart = existing.surah === target.surah && existing.ayah === target.ayah;
    if (!atStart) this.#offer = existing.id;
    return { thread: existing, resumed: !atStart };
  }

  #startDraft(
    intent: EntryIntent | null,
    target: ReaderTarget,
    origin: ReadingThread["origin"],
    scope: string,
    exact: boolean,
  ): EnterResult {
    const start = exact ? null : rangeStart(scope);
    const draft = this.#newThread({
      origin,
      originRef: intent?.ref ?? null,
      scope,
      boundEnd: intent?.boundEnd ?? target.boundEnd ?? boundFromScope(scope),
      surah: start?.surah ?? target.surah,
      ayah: start?.ayah ?? target.ayah,
      sourceId: target.sourceId,
    });
    this.#draft = draft;
    this.#setTab(draft.id, target.scope);
    return { thread: draft, resumed: false };
  }

  enter(target: ReaderTarget): EnterResult {
    this.syncOwner();
    const intent = consumeEntry();
    this.#offer = null;
    const resumedIntent = this.#resumeFromIntent(intent, target);
    if (resumedIntent !== null) return resumedIntent;
    const kept = this.#keepCurrentTab(intent, target);
    if (kept !== null) return kept;
    const origin = originOf(intent);
    const scope = intent?.scope ?? target.scope;
    const exact = target.exact || intent?.exact === true;
    const resumedScope = this.#resumeOpenInScope(origin, scope, exact, target);
    if (resumedScope !== null) return resumedScope;
    return this.#startDraft(intent, target, origin, scope, exact);
  }

  cursor(surah: number, ayah: number, sourceId: string | null): void {
    const thread = this.current ?? this.#implicitThread(surah, ayah, sourceId);
    const moved = thread.surah !== surah || thread.ayah !== ayah || thread.sourceId !== sourceId;
    if (!moved) return;
    this.#write({
      ...thread,
      surah,
      ayah,
      sourceId,
      localPage: null,
      ratio: null,
      device: this.#device,
      updatedAt: nowIso(),
    });
    this.#bumpProgress(surah, ayah);
  }

  anchor(localPage: number, ratio: number): void {
    const thread = this.current;
    if (thread === null || thread === this.#draft) return;
    const rounded = roundRatio(ratio);
    if (thread.localPage === localPage && thread.ratio === rounded) return;
    this.#write({
      ...thread,
      localPage,
      ratio: rounded,
      device: this.#device,
      updatedAt: nowIso(),
    });
  }

  noteRead(surah: number, ayah: number): void {
    let thread = this.current;
    if (thread === null || thread.endedAt !== null) return;
    const ahead = compareVerse({ surah, ayah }, thread) > 0;
    if (thread === this.#draft || ahead) {
      thread = {
        ...thread,
        surah: ahead ? surah : thread.surah,
        ayah: ahead ? ayah : thread.ayah,
        localPage: ahead ? null : thread.localPage,
        ratio: ahead ? null : thread.ratio,
        device: this.#device,
        updatedAt: nowIso(),
      };
      this.#write(thread);
    }
    this.#bumpProgress(surah, ayah);
    if (thread.boundEnd === null) return;
    const end = parseVerseKey(thread.boundEnd);
    if (end === null || compareVerse({ surah, ayah }, end) < 0) return;
    this.#end(thread, "completed");
  }

  startOver(): ReadingThread | null {
    const thread = this.current;
    if (thread === null) return null;
    this.#offer = null;
    if (thread !== this.#draft) this.#end(thread, "restarted");
    const start = scopeStart(thread.scope);
    const draft = this.#newThread({
      origin: thread.origin,
      originRef: thread.originRef,
      scope: thread.scope,
      boundEnd: thread.boundEnd,
      surah: start?.surah ?? thread.surah,
      ayah: start?.ayah ?? 1,
      sourceId: thread.sourceId,
    });
    this.#draft = draft;
    this.#setTab(draft.id, this.#tabScope ?? thread.scope);
    return draft;
  }

  dismissOffer(): void {
    this.#offer = null;
  }

  markResume(id: string): void {
    markEntry({ origin: "resume", threadId: id });
  }

  dismiss(id: string): void {
    const thread = this.#find(id);
    if (thread === undefined || thread.endedAt !== null) return;
    this.#end(thread, "dismissed");
  }

  remove(id: string): void {
    const thread = this.#find(id);
    this.#archive = {
      ...this.#archive,
      items: this.#archive.items.filter((t) => t.id !== id),
    };
    if (this.#tabId === id) this.#clearTab();
    if (this.#accountOwnerId() === null) {
      this.#env = { ...this.#env, threads: this.#env.threads.filter((t) => t.id !== id) };
      this.#persist.schedule();
      return;
    }
    if (thread === undefined) return;
    this.#write({ ...thread, state: "deleted", updatedAt: nowIso() });
  }

  async clearHistory(): Promise<HistoryClear | null> {
    this.syncOwner();
    await this.#loadWholeArchive();
    if (!this.#archive.loaded || this.#archive.next !== null) return null;
    const now = this.#now();
    const ended = new Map<string, ReadingThread>();
    for (const thread of [...this.#env.threads, ...this.#archive.items]) {
      if (thread.state === "deleted" || isOpen(thread, now) || ended.has(thread.id)) continue;
      ended.set(thread.id, thread);
    }
    const threads = [...ended.values()];
    for (const thread of threads) {
      if (this.#tabId === thread.id) this.#clearTab();
      this.#write({ ...thread, state: "deleted", updatedAt: nowIso() });
    }
    this.#archive = { items: [], next: null, loading: false, loaded: true };
    return { owner: this.#owner, threads };
  }

  restoreHistory(clear: HistoryClear): void {
    this.syncOwner();
    if (clear.owner !== this.#owner) return;
    for (const thread of clear.threads) {
      const tombstone = this.#env.threads.find((t) => t.id === thread.id);
      this.#write({ ...thread, updatedAt: restoreStamp(tombstone) });
    }
    this.#archive = {
      items: [...clear.threads].sort(byNewest),
      next: null,
      loading: false,
      loaded: true,
    };
  }

  importThreads(threads: readonly ReadingThread[]): number {
    this.syncOwner();
    const known = new Set(this.#env.threads.map((t) => t.id));
    let added = 0;
    for (const thread of threads) {
      if (known.has(thread.id) || thread.state === "deleted") continue;
      known.add(thread.id);
      this.#write({
        ...thread,
        deviceId: null,
        identityStamp: null,
        cursorStamp: null,
        lifecycleStamp: null,
        dirty: false,
        rejected: false,
      });
      added += 1;
    }
    return added;
  }

  async #loadWholeArchive(): Promise<void> {
    await this.loadArchive(true);
    for (let page = 0; page < MAX_ARCHIVE_PAGES; page += 1) {
      const cursor = this.#archive.next;
      if (!this.#archive.loaded || cursor === null) return;
      await this.loadArchive();
      if (this.#archive.next === cursor) return;
    }
  }

  async loadArchive(reset = false): Promise<void> {
    this.#ensureHydrated();
    const prev = this.#archive;
    if (prev.loading || (!reset && prev.loaded && prev.next === null)) return;
    const ownerId = this.#accountOwnerId();
    if (ownerId === null) {
      const now = this.#now();
      const items = this.#env.threads.filter((t) => t.state !== "deleted" && !isOpen(t, now));
      this.#archive = { items, next: null, loading: false, loaded: true };
      return;
    }
    const cursor = reset ? null : prev.next;
    this.#archive = { ...prev, items: reset ? [] : prev.items, loading: true };
    const query = new URLSearchParams({ limit: String(ARCHIVE_PAGE) });
    if (cursor !== null) query.set("before", cursor);
    try {
      const res = await this.#auth.get<unknown>(`/reading-session/v1/archive?${query}`);
      const page = res.ok ? decodeArchivePage(res.data) : null;
      if (this.#accountOwnerId() !== ownerId) return;
      if (page === null) {
        this.#archive = { ...this.#archive, loading: false };
        return;
      }
      const seen = new Set(this.#archive.items.map((t) => t.id));
      this.#archive = {
        items: [...this.#archive.items, ...page.sessions.filter((t) => !seen.has(t.id))],
        next: page.next,
        loading: false,
        loaded: true,
      };
    } catch {
      this.#archive = { ...this.#archive, loading: false };
    }
  }

  onAuthTransition(): void {
    this.syncOwner();
    const ownerId = this.#accountOwnerId();
    if (ownerId !== null) this.#registerFor(ownerId);
  }

  syncOwner(): void {
    this.#ensureHydrated();
    const next = this.#resolveOwner();
    if (next === this.#owner) return;
    this.#flushPending();
    const absorbing = this.#owner === LOCAL_OWNER && next !== LOCAL_OWNER;
    const local = absorbing ? this.#env : null;
    this.#owner = next;
    this.#unregisterCurrent();
    this.#cappedIds.clear();
    this.#fullPullSeen = null;
    this.#archive = { items: [], next: null, loading: false, loaded: false };
    this.#load(next);
    if (local !== null) this.#absorb(local);
  }

  dirtyRows(): readonly SessionWireRow[] {
    const dirty = this.#env.threads.filter((t) => t.dirty && !t.rejected && t.id.length === 36);
    const ready = dirty.filter((t) => !this.#cappedIds.has(t.id));
    const waiting = dirty.filter((t) => this.#cappedIds.has(t.id));
    const threads = [...ready, ...waiting].map((t) => wireOf(t));
    const progress = Object.entries(this.#env.progress)
      .filter(([, row]) => row.dirty === true)
      .map(([surah, row]) => ({
        kind: "progress.upsert" as const,
        surah: Number(surah),
        furthestAyah: row.furthestAyah,
        updatedAt: row.updatedAt,
      }));
    return [...threads, ...progress].slice(0, SYNC_PAGE);
  }

  #mergeRoundRows(
    round: SessionRound,
    sent: readonly SessionWireRow[],
    byId: Map<string, ReadingThread>,
    progressNow: Map<number, SurahProgress>,
  ): void {
    const sentById = new Map(sent.flatMap((row) => (row.kind === "session.upsert" ? [[row.id, row] as const] : [])));
    for (const result of round.results) {
      this.#applyResult(result, sentById.get(result.id), byId);
      this.#applyProgressAck(result, sent, progressNow);
    }
    for (const row of round.sessions) {
      this.#observeRow(row);
      const mine = byId.get(row.id);
      const merged = mine === undefined ? row : mergeRow(mine, row);
      byId.set(row.id, { ...merged, deviceName: row.deviceName });
      this.#fullPullSeen?.add(row.id);
    }
    for (const tombstone of round.tombstones) this.#applyTombstone(tombstone, byId);
    for (const row of round.progress) {
      const prev = progressNow.get(row.surah);
      if (prev === undefined || row.furthestAyah >= prev.furthestAyah) {
        progressNow.set(row.surah, { furthestAyah: row.furthestAyah, updatedAt: row.updatedAt });
      }
    }
  }

  #nextCursor(reset: boolean, round: SessionRound): { since: number; after: number } {
    if (reset) return { since: 0, after: -1 };
    if (round.more && this.#env.since === 0) return { since: 0, after: round.rev };
    return { since: round.rev, after: -1 };
  }

  #markUnseenGone(byId: Map<string, ReadingThread>): void {
    const seen = this.#fullPullSeen;
    if (seen === null) return;
    for (const [id, thread] of byId) {
      if (!thread.dirty && !seen.has(id)) byId.set(id, this.#goneLocally(thread));
    }
    this.#fullPullSeen = null;
  }

  applyRound(round: SessionRound, sent: readonly SessionWireRow[]) {
    this.#clock?.onServerTime(round.serverTime);
    this.#reloadFromStorage(this.#owner);

    const epochChanged = this.#env.epoch !== null && round.syncEpoch !== this.#env.epoch;
    const restored = epochChanged || this.#env.since > round.latestRev;
    const belowFloor = this.#env.since > 0 && this.#env.since < round.tombstoneFloor;

    const byId = new Map(this.#env.threads.map((t) => [t.id, t]));
    const progressNow = new Map(
      Object.entries(this.#env.progress).map(([surah, row]) => [Number(surah), row] as const),
    );
    this.#mergeRoundRows(round, sent, byId, progressNow);

    if (belowFloor) this.#fullPullSeen = new Set();
    if (restored) {
      for (const [id, thread] of byId) byId.set(id, { ...thread, dirty: true });
    }

    const reset = restored || belowFloor;
    const { since, after } = this.#nextCursor(reset, round);
    if (!reset && !round.more) this.#markUnseenGone(byId);

    this.#env = {
      ...this.#env,
      threads: mergeThreads([...byId.values()], [], this.#now()),
      progress: Object.fromEntries(progressNow),
      since,
      after,
      epoch: round.syncEpoch ?? this.#env.epoch,
    };
    this.#store();

    return { more: reset || round.more || this.#hasMoreDirty(round, sent) };
  }

  #hasMoreDirty(round: SessionRound, sent: readonly SessionWireRow[]): boolean {
    if (sent.length < SYNC_PAGE) return false;
    const progressed = round.results.some((r) => r.status === "applied" || r.status === "superseded");
    return progressed && this.dirtyRows().length > 0;
  }

  #observeRow(row: ThreadStamps): void {
    this.#clock?.observe(row.identityStamp);
    this.#clock?.observe(row.cursorStamp);
    this.#clock?.observe(row.lifecycleStamp);
  }

  #applyResult(result: RowResult, sent: SessionWireRow | undefined, byId: Map<string, ReadingThread>): void {
    const mine = byId.get(result.id);
    if (mine === undefined || sent === undefined || sent.kind !== "session.upsert") return;
    const unchanged =
      mine.identityStamp === (sent.identityStamp ?? null) &&
      mine.cursorStamp === (sent.cursorStamp ?? null) &&
      mine.lifecycleStamp === (sent.lifecycleStamp ?? null);
    this.#cappedIds.delete(result.id);
    if (result.status === "capped") {
      this.#cappedIds.add(result.id);
      this.#capped = this.#cappedIds.size;
      return;
    }
    this.#capped = this.#cappedIds.size;
    if (result.status === "rejected") {
      if (unchanged) byId.set(result.id, { ...mine, rejected: true });
      this.#rejected = [...byId.values()].filter((t) => t.rejected).length;
      return;
    }
    if (!unchanged) return;
    if (result.stamps === null) {
      byId.set(result.id, this.#goneLocally(mine));
      return;
    }
    const adopt = (stamp: string | null | undefined, local: string | null): string | null =>
      stamp !== null && stamp !== undefined && local !== null && stamp < local ? stamp : local;
    const adopted = {
      ...mine,
      identityStamp: adopt(result.stamps.identity, mine.identityStamp),
      cursorStamp: adopt(result.stamps.cursor, mine.cursorStamp),
      lifecycleStamp: adopt(result.stamps.lifecycle, mine.lifecycleStamp),
      dirty: false,
      rejected: false,
    };
    byId.set(result.id, adopted);
  }

  #applyProgressAck(result: RowResult, sent: readonly SessionWireRow[], progress: Map<number, SurahProgress>): void {
    if (result.status === "rejected" || !result.id.startsWith("progress:")) return;
    const surah = Number(result.id.slice("progress:".length));
    const row = sent.find((m) => m.kind === "progress.upsert" && m.surah === surah);
    const current = progress.get(surah);
    if (row?.kind !== "progress.upsert" || current === undefined) return;
    if (current.furthestAyah === row.furthestAyah) {
      progress.set(surah, { furthestAyah: current.furthestAyah, updatedAt: current.updatedAt });
    }
  }

  #applyTombstone(tombstone: ThreadTombstone, byId: Map<string, ReadingThread>): void {
    this.#observeRow(tombstone);
    const mine = byId.get(tombstone.id);
    if (mine === undefined) return;
    const localWins = mine.lifecycleStamp !== null && compareStamps(mine.lifecycleStamp, tombstone.lifecycleStamp) > 0;
    if (localWins) return;
    if (mine.dirty) {
      byId.set(tombstone.id, {
        ...mine,
        state: "deleted",
        lifecycleStamp: tombstone.lifecycleStamp,
      });
      return;
    }
    byId.set(tombstone.id, {
      ...mine,
      state: "deleted",
      lifecycleStamp: tombstone.lifecycleStamp,
    });
    if (this.#tabId === tombstone.id) this.#clearTab();
  }

  #goneLocally(thread: ReadingThread): ReadingThread {
    return {
      ...thread,
      state: "deleted",
      lifecycleStamp: this.#clock?.stamp() ?? thread.lifecycleStamp,
      dirty: false,
    };
  }

  #find(id: string): ReadingThread | undefined {
    if (this.#draft?.id === id) return this.#draft;
    return this.#env.threads.find((t) => t.id === id) ?? this.#archive.items.find((t) => t.id === id);
  }

  #openInScope(scope: string, surah: number): ReadingThread | undefined {
    const surahScope = scope.startsWith("surah:");
    return this.open.find(
      (t) => t.scope === scope || (surahScope && t.scope.startsWith("surah:") && t.surah === surah),
    );
  }

  #newThread(fields: {
    origin: SessionOrigin;
    originRef: string | null;
    scope: string;
    boundEnd: string | null;
    surah: number;
    ayah: number;
    sourceId: string | null;
  }): ReadingThread {
    const now = nowIso();
    return {
      id: newEntityId(),
      ...fields,
      localPage: null,
      ratio: null,
      device: this.#device,
      startedAt: now,
      updatedAt: now,
      endedAt: null,
      endReason: null,
      state: "open",
      deviceId: null,
      deviceName: null,
      identityStamp: null,
      cursorStamp: null,
      lifecycleStamp: null,
      dirty: false,
      rejected: false,
      extras: {},
    };
  }

  #implicitThread(surah: number, ayah: number, sourceId: string | null): ReadingThread {
    const draft = this.#newThread({
      origin: "link",
      originRef: null,
      scope: `surah:${surah}`,
      boundEnd: null,
      surah,
      ayah,
      sourceId,
    });
    this.#draft = draft;
    this.#setTab(draft.id, draft.scope);
    return draft;
  }

  #reopen(thread: ReadingThread): ReadingThread {
    const reopened: ReadingThread = {
      ...thread,
      state: "open",
      endedAt: null,
      endReason: null,
      updatedAt: nowIso(),
    };
    this.#write(reopened);
    return reopened;
  }

  #end(thread: ReadingThread, reason: EndReason): void {
    const now = nowIso();
    this.#write({ ...thread, state: "ended", endedAt: now, endReason: reason, updatedAt: now });
    if (this.#offer === thread.id) this.#offer = null;
  }

  #write(thread: ReadingThread): void {
    this.syncOwner();
    if (this.#draft?.id === thread.id) this.#draft = null;
    const prev = this.#env.threads.find((t) => t.id === thread.id);
    const lifecycleMoved =
      prev === undefined ||
      prev.state !== thread.state ||
      prev.endedAt !== thread.endedAt ||
      prev.endReason !== thread.endReason;
    const row = this.#stamped(thread, prev, lifecycleMoved);
    this.#env = {
      ...this.#env,
      threads: mergeThreads(
        this.#env.threads.filter((t) => t.id !== row.id),
        [row],
        this.#now(),
      ),
    };
    if (lifecycleMoved) this.#writeNow();
    else this.#persist.schedule();
    if (this.#accountOwnerId() !== null) this.#schedulePush.schedule();
  }

  #stamped(thread: ReadingThread, prev: ReadingThread | undefined, lifecycleMoved: boolean): ReadingThread {
    const clock = this.#clock;
    if (clock === null) return thread;
    const cursorMoved = hasCursorMoved(thread, prev);
    const deviceId = cursorMoved ? (this.#deviceId ?? thread.deviceId) : thread.deviceId;
    return {
      ...thread,
      deviceId: deviceId ?? this.#deviceId,
      identityStamp: thread.identityStamp ?? clock.stamp(),
      cursorStamp: cursorMoved || thread.cursorStamp === null ? clock.stamp() : thread.cursorStamp,
      lifecycleStamp: lifecycleMoved || thread.lifecycleStamp === null ? clock.stamp() : thread.lifecycleStamp,
      dirty: true,
      rejected: false,
    };
  }

  #now(): number {
    return this.#clock?.now() ?? Date.now();
  }

  #bumpProgress(surah: number, ayah: number): void {
    const prev = this.#env.progress[surah];
    if (prev !== undefined && prev.furthestAyah >= ayah) return;
    const account = this.#accountOwnerId() !== null;
    const row: SurahProgress = account
      ? { furthestAyah: ayah, updatedAt: nowIso(), dirty: true }
      : { furthestAyah: ayah, updatedAt: nowIso() };
    this.#env = { ...this.#env, progress: { ...this.#env.progress, [surah]: row } };
    this.#persist.schedule();
    if (account) this.#schedulePush.schedule();
  }

  #setTab(id: string, scope: string): void {
    this.#tabId = id;
    this.#tabScope = scope;
    writeRaw("session", TAB_KEY, JSON.stringify({ id, scope }));
  }

  #clearTab(): void {
    this.#tabId = null;
    this.#tabScope = null;
    this.#draft = null;
    writeRaw("session", TAB_KEY, "");
  }

  #loadTab(): void {
    const obj = parseTabRecord(readRaw("session", TAB_KEY));
    const id = asString(obj?.id);
    const scope = asString(obj?.scope);
    if (id === undefined || scope === undefined) return;
    const thread = isUuidV7(id) ? undefined : this.#legacyTabTarget(id);
    this.#tabId = thread ?? id;
    this.#tabScope = scope;
  }

  #legacyTabTarget(id: string): string | undefined {
    return this.#env.threads.find((t) => t.id === uuidV7FromLegacy(id, Date.parse(t.startedAt)))?.id;
  }

  #resolveOwner(): string {
    if (this.#state.authenticated && this.#state.user !== null) return String(this.#state.user.id);
    return LOCAL_OWNER;
  }

  #accountOwnerId(): number | null {
    if (this.#owner === LOCAL_OWNER) return null;
    const id = Number(this.#owner);
    return Number.isSafeInteger(id) && id > 0 ? id : null;
  }

  #ensureHydrated(): void {
    if (this.#hydrated || !browser) return;
    this.#hydrated = true;
    this.#owner = this.#resolveOwner();
    this.#load(this.#owner);
    this.#loadTab();
    this.#pruneIdleAccounts();
    onPageHide(() => this.#flushPending());
    window.addEventListener("storage", (event) => {
      if (event.key === keyFor(this.#owner)) this.#reloadFromStorage(this.#owner);
    });
  }

  #readStored(owner: string): SessionsEnvelope | undefined {
    const raw = readJSON(keyFor(owner));
    if (isNewerStore(raw)) {
      this.#futureStore = true;
      return undefined;
    }
    const env = decodeEnvelope(raw);
    if (env === undefined) return undefined;
    return { ...env, threads: this.#rekeyLegacy(env.threads) };
  }

  #rekeyLegacy(threads: readonly ReadingThread[]): readonly ReadingThread[] {
    if (threads.every((t) => isUuidV7(t.id))) return threads;
    const rekeyed = threads.map((thread) => {
      if (isUuidV7(thread.id)) return thread;
      const id = uuidV7FromLegacy(thread.id, Date.parse(thread.startedAt));
      if (this.#tabId === thread.id) this.#tabId = id;
      return { ...thread, id, dirty: true, rejected: false };
    });
    this.#persist.schedule();
    return rekeyed;
  }

  #stampLoaded(threads: readonly ReadingThread[]): readonly ReadingThread[] {
    const clock = this.#clock;
    if (clock === null) return threads;
    return threads.map((thread) => {
      if (thread.cursorStamp !== null) return thread;
      const at = Date.parse(thread.updatedAt);
      const stamp = clock.stampAt(Number.isFinite(at) ? at : 0);
      return {
        ...thread,
        deviceId: thread.deviceId ?? this.#deviceId,
        identityStamp: stamp,
        cursorStamp: stamp,
        lifecycleStamp: stamp,
        dirty: true,
      };
    });
  }

  #load(owner: string): void {
    this.#futureStore = false;
    const accountId = owner === LOCAL_OWNER ? null : owner;
    this.#deviceId = accountId === null ? null : deviceIdFor(accountId);
    this.#clock =
      accountId === null || this.#deviceId === null ? null : createClock(this.#deviceId, localClockStorage(accountId));
    const stored = this.#readStored(owner);
    const env = stored ?? emptyEnvelope();
    this.#env = { ...env, threads: [...this.#stampLoaded(env.threads)] };
    for (const thread of env.threads) this.#observeRow(thread);
    this.#rejected = env.threads.filter((t) => t.rejected).length;
    this.#capped = 0;
    if (accountId !== null) {
      this.#env = { ...this.#env, lastSeenAt: Date.now() };
      this.#persist.schedule();
    }
  }

  #reloadFromStorage(owner: string): void {
    if (owner !== this.#owner) return;
    const stored = this.#readStored(owner);
    if (stored === undefined) return;
    this.#env = {
      ...this.#env,
      threads: mergeThreads(this.#env.threads, stored.threads, this.#now()),
      progress: mergeProgress(this.#env.progress, stored.progress),
      since: this.#env.since === 0 ? 0 : Math.max(this.#env.since, stored.since),
      epoch: this.#env.epoch ?? stored.epoch,
    };
  }

  #writeNow(): void {
    if (!browser || this.#futureStore) return;
    this.#reloadFromStorage(this.#owner);
    this.#store();
  }

  #store(): void {
    if (!browser || this.#futureStore) return;
    const landed = tryWriteJSON(keyFor(this.#owner), this.#env);
    if (landed === this.#storageFailed) {
      this.#storageFailed = !landed;
      this.#engine.setStorageDegraded?.(!landed);
    }
  }

  #flushPending(): void {
    this.#persist.flush();
    this.#schedulePush.flush();
  }

  #absorb(local: SessionsEnvelope): void {
    if (local.threads.length === 0 && Object.keys(local.progress).length === 0) return;
    const clock = this.#clock;
    const threads = local.threads.map((thread) => {
      const at = Date.parse(thread.updatedAt);
      const stamp = clock?.stampAt(Number.isFinite(at) ? at : 0) ?? null;
      return {
        ...thread,
        deviceId: this.#deviceId,
        identityStamp: stamp,
        cursorStamp: stamp,
        lifecycleStamp: stamp,
        dirty: true,
        rejected: false,
      };
    });
    const progress = Object.fromEntries(
      Object.entries(local.progress).map(([surah, row]) => [surah, { ...row, dirty: true }]),
    );
    this.#env = {
      ...this.#env,
      threads: mergeThreads(this.#env.threads, threads, this.#now()),
      progress: mergeProgress(this.#env.progress, progress),
    };
    removeJSON(keyFor(LOCAL_OWNER));
    this.#persist.schedule();
    this.#schedulePush.schedule();
  }

  #push(): void {
    const ownerId = this.#accountOwnerId();
    if (ownerId === null || this.#registered !== sessionsDomainFor(ownerId)) return;
    this.#persist.flush();
    void this.#engine.flush(sessionsDomainFor(ownerId)).catch(() => undefined);
  }

  #pruneIdleAccounts(): void {
    const prefix = keyFor("");
    const now = Date.now();
    try {
      const keys = Object.keys(localStorage).filter(
        (key) => key.startsWith(prefix) && key !== keyFor(this.#owner) && key !== keyFor(LOCAL_OWNER),
      );
      for (const key of keys) {
        const env = decodeEnvelope(readJSON(key));
        if (env === undefined || env.lastSeenAt === 0) continue;
        if (now - env.lastSeenAt < IDLE_ACCOUNT_MS) continue;
        tryWriteJSON(key, { ...env, threads: env.threads.filter((t) => t.dirty) });
      }
    } catch {}
  }

  #unregisterCurrent(): void {
    if (this.#registered === null) return;
    this.#unregister(this.#registered);
    this.#registered = null;
  }

  #registerFor(ownerId: number): void {
    const name = sessionsDomainFor(ownerId);
    if (this.#registered === name) return;
    this.#unregisterCurrent();
    if (this.#futureStore) return;
    const isCurrent = (): boolean => this.#registered === name && this.#accountOwnerId() === ownerId;
    const adapter = createSessionsDomain(
      this.#auth,
      this.#state,
      ownerId,
      {
        dirtyRows: () => this.dirtyRows(),
        position: () => ({ since: this.#env.since, after: this.#env.after }),
        applyRound: (round, sent) => this.applyRound(round, sent),
        onUpgradeRequired: () => {
          this.#updateRequired = true;
        },
      },
      {
        isCurrent,
        onAccountMismatch: () => {
          if (!isCurrent()) return;
          this.#unregisterCurrent();
          this.#state.notifySessionLost?.();
        },
      },
    );
    this.#register(adapter);
    this.#registered = name;
    this.#engine.start();
    this.#push();
    void this.#engine.flush(name).catch(() => undefined);
  }
}

export const sessions: SessionsStore = new SessionsStore();
