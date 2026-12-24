import type { JsonRecord, JsonValue } from "#lib/storage/decoders.js";
import { asArray, asLiteral, asNumber, asObject, asString } from "#lib/storage/index.js";
import { parseStamp } from "#lib/sync/merge.js";

export const SESSIONS_SCHEMA_VERSION = 3;
export const STALE_AFTER_MS = 30 * 24 * 60 * 60 * 1000;
export const LOCAL_THREAD_CAP = 60;

export const SESSION_ORIGINS = ["index", "search", "bookmark", "card", "snippet", "link"] as const;
export type SessionOrigin = (typeof SESSION_ORIGINS)[number];
export const END_REASONS = ["completed", "restarted", "dismissed"] as const;
export type EndReason = (typeof END_REASONS)[number];
export const DEVICES = ["phone", "tablet", "desktop"] as const;
export type DeviceKind = (typeof DEVICES)[number];

export const THREAD_STATES = ["open", "ended", "deleted"] as const;
export type ThreadState = (typeof THREAD_STATES)[number];

export interface ThreadStamps {
  readonly identityStamp: string | null;
  readonly cursorStamp: string | null;
  readonly lifecycleStamp: string | null;
}

export interface ReadingThread extends ThreadStamps {
  readonly id: string;
  readonly origin: SessionOrigin;
  readonly originRef: string | null;
  readonly scope: string;
  readonly boundEnd: string | null;
  readonly surah: number;
  readonly ayah: number;
  readonly localPage: number | null;
  readonly ratio: number | null;
  readonly sourceId: string | null;
  readonly device: DeviceKind;
  readonly startedAt: string;
  readonly updatedAt: string;
  readonly endedAt: string | null;
  readonly endReason: EndReason | null;
  readonly state: ThreadState;
  readonly deviceId: string | null;
  readonly deviceName: string | null;
  readonly dirty: boolean;
  readonly rejected: boolean;
  readonly acked?: boolean;
  readonly restamped?: boolean;
  readonly extras: Readonly<Record<string, JsonValue>>;
}

export interface SurahProgress {
  readonly furthestAyah: number;
  readonly updatedAt: string;
  readonly dirty?: boolean;
}

export type ProgressBySurah = Readonly<Record<number, SurahProgress>>;

export interface SyncPosition {
  readonly since: number;
  readonly after: number;
  readonly base: number;
  readonly sweep: boolean;
  readonly history: boolean;
  readonly epoch: string | null;
}

export interface PendingDelete {
  readonly id: string;
  readonly stamp: string;
}

export interface SessionsEnvelope extends SyncPosition {
  readonly v: number;
  readonly threads: readonly ReadingThread[];
  readonly progress: ProgressBySurah;
  readonly seen: readonly string[];
  readonly purged: number;
  readonly lastSeenAt: number;
  readonly pendingDeletes: readonly PendingDelete[];
}

export type SessionWireRow =
  | ({ readonly kind: "session.upsert"; readonly id: string } & Partial<ReadingThread>)
  | {
      readonly kind: "progress.upsert";
      readonly surah: number;
      readonly furthestAyah: number;
      readonly updatedAt: string;
    };

export type RowStatus = "applied" | "superseded" | "rejected" | "capped";

export interface RowResult {
  readonly id: string;
  readonly status: RowStatus;
  readonly stamps: Partial<Record<"identity" | "cursor" | "lifecycle", string | null>> | null;
}

export interface ThreadTombstone extends ThreadStamps {
  readonly id: string;
}

export interface SessionRound {
  readonly serverTime: number;
  readonly syncEpoch: string | null;
  readonly results: readonly RowResult[];
  readonly sessions: readonly ReadingThread[];
  readonly tombstones: readonly ThreadTombstone[];
  readonly progress: readonly ({ readonly surah: number } & SurahProgress)[];
  readonly rev: number;
  readonly latestRev: number;
  readonly more: boolean;
  readonly tombstoneFloor: number;
  readonly history: boolean;
}

export interface ArchivePage {
  readonly sessions: readonly ReadingThread[];
  readonly next: string | null;
}

export function emptyEnvelope(): SessionsEnvelope {
  return {
    v: SESSIONS_SCHEMA_VERSION,
    threads: [],
    progress: {},
    since: 0,
    after: -1,
    base: 0,
    sweep: false,
    history: false,
    epoch: null,
    seen: [],
    purged: 0,
    lastSeenAt: 0,
    pendingDeletes: [],
  };
}

function decodePendingDelete(raw: unknown): PendingDelete | undefined {
  const obj = asObject(raw);
  const id = asString(obj?.id);
  const stamp = asString(obj?.stamp);
  return id === undefined || stamp === undefined ? undefined : { id, stamp };
}

export function isOpen(thread: ReadingThread, nowMs: number = Date.now()): boolean {
  if (thread.state !== "open" || thread.endedAt !== null) return false;
  const touched = touchedAt(thread);
  return Number.isFinite(touched) && nowMs - touched < STALE_AFTER_MS;
}

export function touchedAt(thread: ReadingThread): number {
  const stamp = thread.cursorStamp === null ? null : parseStamp(thread.cursorStamp);
  return stamp === null ? Date.parse(thread.updatedAt) : stamp.ms;
}

export function byNewest(a: ReadingThread, b: ReadingThread): number {
  const [left, right] = [touchedAt(a), touchedAt(b)];
  if (left !== right) return left > right ? -1 : 1;
  if (a.id === b.id) return 0;
  return a.id > b.id ? -1 : 1;
}

export function parseVerseKey(key: string): { surah: number; ayah: number } | null {
  const match = /^(\d{1,3}):(\d{1,3})$/u.exec(key);
  if (match === null) return null;
  const surah = Number(match[1]);
  const ayah = Number(match[2]);
  if (surah < 1 || surah > 114 || ayah < 1 || ayah > 286) return null;
  return { surah, ayah };
}

export function compareVerse(a: { surah: number; ayah: number }, b: { surah: number; ayah: number }): number {
  return a.surah !== b.surah ? a.surah - b.surah : a.ayah - b.ayah;
}

const SCOPE_RE =
  /^(?:(?:surah|page|juz|hizb):\d{1,3}|snippet:[A-Za-z0-9._-]{1,64}|range:\d{1,3}:\d{1,3}-\d{1,3}:\d{1,3})$/u;

export function isScope(raw: string): boolean {
  return SCOPE_RE.test(raw);
}

function stringOrNull(raw: unknown): string | null {
  const value = asString(raw);
  return value !== undefined && value.length > 0 ? value : null;
}

function numberOrNull(raw: unknown, min: number, max: number): number | null {
  return asNumber(raw, min, max) ?? null;
}

const KNOWN_THREAD_FIELDS = new Set([
  "id",
  "kind",
  "origin",
  "originRef",
  "scope",
  "boundEnd",
  "surah",
  "ayah",
  "localPage",
  "ratio",
  "sourceId",
  "device",
  "deviceId",
  "deviceName",
  "startedAt",
  "updatedAt",
  "endedAt",
  "endReason",
  "state",
  "identityStamp",
  "cursorStamp",
  "lifecycleStamp",
  "dirty",
  "rejected",
  "acked",
  "restamped",
  "rev",
  "extras",
]);

function extrasOf(obj: JsonRecord) {
  const stored = asObject(obj.extras) ?? {};
  const unknown = Object.entries(obj).filter(([key]) => !KNOWN_THREAD_FIELDS.has(key));
  return { ...stored, ...Object.fromEntries(unknown) };
}

function stateOf(obj: JsonRecord): ThreadState {
  const state = asLiteral<ThreadState>(obj.state, THREAD_STATES);
  if (state !== undefined) return state;
  return stringOrNull(obj.endedAt) === null ? "open" : "ended";
}

function verseKeyOrNull(raw: unknown): string | null {
  const key = stringOrNull(raw);
  return key !== null && parseVerseKey(key) !== null ? key : null;
}

function syncFlagsOf(obj: JsonRecord) {
  return {
    dirty: obj.dirty === true,
    rejected: obj.rejected === true,
    acked: obj.acked === true || (obj.acked === undefined && obj.dirty !== true),
    restamped: obj.restamped === true,
  };
}

export function decodeThread(raw: unknown): ReadingThread | null {
  const obj = asObject(raw);
  if (!obj) return null;
  const id = asString(obj.id);
  const scope = asString(obj.scope);
  const surah = asNumber(obj.surah, 1, 114);
  const ayah = asNumber(obj.ayah, 1, 286);
  const startedAt = asString(obj.startedAt);
  const updatedAt = asString(obj.updatedAt);
  if (
    id === undefined ||
    id.length !== 36 ||
    scope === undefined ||
    surah === undefined ||
    ayah === undefined ||
    startedAt === undefined ||
    updatedAt === undefined
  ) {
    return null;
  }
  const endedAt = stringOrNull(obj.endedAt);
  const endReason = asLiteral<EndReason>(obj.endReason, END_REASONS) ?? "dismissed";
  return {
    id,
    origin: asLiteral<SessionOrigin>(obj.origin, SESSION_ORIGINS) ?? "link",
    originRef: stringOrNull(obj.originRef),
    scope,
    boundEnd: verseKeyOrNull(obj.boundEnd),
    surah,
    ayah,
    localPage: numberOrNull(obj.localPage, 1, 10_000),
    ratio: numberOrNull(obj.ratio, 0, 1),
    sourceId: stringOrNull(obj.sourceId),
    device: asLiteral<DeviceKind>(obj.device, DEVICES) ?? "desktop",
    startedAt,
    updatedAt,
    endedAt,
    endReason: endedAt === null ? null : endReason,
    state: stateOf(obj),
    deviceId: stringOrNull(obj.deviceId),
    deviceName: stringOrNull(obj.deviceName),
    identityStamp: stringOrNull(obj.identityStamp),
    cursorStamp: stringOrNull(obj.cursorStamp),
    lifecycleStamp: stringOrNull(obj.lifecycleStamp),
    ...syncFlagsOf(obj),
    extras: extrasOf(obj),
  };
}

function decodeTombstone(raw: unknown): ThreadTombstone | undefined {
  const obj = asObject(raw);
  const id = asString(obj?.id);
  if (obj === undefined || id === undefined || obj.state !== "deleted") return undefined;
  return {
    id,
    identityStamp: stringOrNull(obj.identityStamp),
    cursorStamp: stringOrNull(obj.cursorStamp),
    lifecycleStamp: stringOrNull(obj.lifecycleStamp),
  };
}

export function decodeProgressRow(raw: unknown): ({ surah: number } & SurahProgress) | undefined {
  const obj = asObject(raw);
  if (!obj) return undefined;
  const surah = asNumber(obj.surah, 1, 114);
  const furthestAyah = asNumber(obj.furthestAyah, 1, 286);
  const updatedAt = asString(obj.updatedAt);
  if (surah === undefined || furthestAyah === undefined || updatedAt === undefined) return undefined;
  return obj.dirty === true ? { surah, furthestAyah, updatedAt, dirty: true } : { surah, furthestAyah, updatedAt };
}

export function decodeEnvelope(raw: unknown): SessionsEnvelope | undefined {
  const obj = asObject(raw);
  if (!obj || isNewerStore(raw)) return undefined;
  const threads = asArray(obj.threads, (row) => decodeThread(row) ?? undefined);
  const progress: Record<number, SurahProgress> = {};
  const progressObj = asObject(obj.progress) ?? {};
  for (const [key, value] of Object.entries(progressObj)) {
    const row = decodeProgressRow({ ...asObject(value), surah: Number(key) });
    if (row !== undefined) {
      const { surah, ...rest } = row;
      progress[surah] = rest;
    }
  }
  return {
    v: SESSIONS_SCHEMA_VERSION,
    threads: [...threads].sort(byNewest),
    progress,
    since: asNumber(obj.since, 0, Number.MAX_SAFE_INTEGER) ?? 0,
    after: asNumber(obj.after, -1, Number.MAX_SAFE_INTEGER) ?? -1,
    base: asNumber(obj.base, 0, Number.MAX_SAFE_INTEGER) ?? 0,
    sweep: obj.sweep === true,
    history: obj.history === true,
    epoch: stringOrNull(obj.epoch),
    seen: asArray(obj.seen, asString),
    purged: asNumber(obj.purged, 0, Number.MAX_SAFE_INTEGER) ?? 0,
    lastSeenAt: asNumber(obj.lastSeenAt, 0, Number.MAX_SAFE_INTEGER) ?? 0,
    pendingDeletes: asArray(obj.pendingDeletes, decodePendingDelete),
  };
}

export function isNewerStore(raw: unknown): boolean {
  const version = asNumber(asObject(raw)?.v, 0, Number.MAX_SAFE_INTEGER);
  return version !== undefined && version > SESSIONS_SCHEMA_VERSION;
}

function decodeResult(raw: unknown): RowResult | undefined {
  const obj = asObject(raw);
  const id = asString(obj?.id);
  const status = asLiteral<RowStatus>(obj?.status, ["applied", "superseded", "rejected", "capped"]);
  if (obj === undefined || id === undefined || status === undefined) return undefined;
  const stamps = asObject(obj.stamps);
  return {
    id,
    status,
    stamps:
      stamps === undefined
        ? null
        : {
            identity: stringOrNull(stamps.identity),
            cursor: stringOrNull(stamps.cursor),
            lifecycle: stringOrNull(stamps.lifecycle),
          },
  };
}

export function decodeSessionRound(raw: unknown): SessionRound | null {
  const obj = asObject(raw);
  if (!obj || !Array.isArray(obj.sessions) || !Array.isArray(obj.progress)) return null;
  const bound = Number.MAX_SAFE_INTEGER;
  const rows = obj.sessions;
  return {
    serverTime: asNumber(obj.serverTime, 0, bound) ?? Date.now(),
    syncEpoch: stringOrNull(obj.syncEpoch),
    results: asArray(obj.results, decodeResult),
    sessions: asArray(rows, (row) => decodeThread(row) ?? undefined),
    tombstones: asArray(rows, decodeTombstone),
    progress: asArray(obj.progress, decodeProgressRow),
    rev: asNumber(obj.rev, 0, bound) ?? 0,
    latestRev: asNumber(obj.latestRev, 0, bound) ?? 0,
    more: obj.more === true,
    tombstoneFloor: asNumber(obj.tombstoneFloor, 0, bound) ?? 0,
    history: obj.history === true,
  };
}

export function decodeArchivePage(raw: unknown): ArchivePage | null {
  const obj = asObject(raw);
  if (!obj || !Array.isArray(obj.sessions)) return null;
  return {
    sessions: asArray(obj.sessions, (row) => decodeThread(row) ?? undefined),
    next: stringOrNull(obj.next),
  };
}
