import type { VerseKey } from "#lib/data/quran.js";
import { asArray, asLiteral, asNumber, asObject, asString } from "#lib/storage/index.js";
import { uuidV5 } from "#lib/sync/ids.js";

export const SURAH_MIN = 1;
export const SURAH_MAX = 114;
export const AYAH_MAX = 286;
export const FOLDER_NAME_MAX = 100;
export const DEFAULT_FOLDER_NAME = "Bookmarks";

const DEFAULT_FOLDER_NAMESPACE = "6f0e4c1a-2b7d-4e59-9a83-5c1d2e3f4a5b";
const REIMPORTED_FOLDER_NAMESPACE = "b1c5a7e2-93d4-4f0b-8a21-6de0f4c9b357";

export function defaultFolderIdFor(owner: number | "local"): string {
  return uuidV5(DEFAULT_FOLDER_NAMESPACE, owner === "local" ? "local" : `user:${owner}`);
}

export function reimportedFolderId(owner: string, backupId: string): string {
  return uuidV5(REIMPORTED_FOLDER_NAMESPACE, `${owner}:${backupId}`);
}

export interface BookmarkFolder {
  readonly id: string;
  readonly name: string;
  readonly isDefault: boolean;
  readonly position: number | null;
  readonly createdAt: string;
  readonly updatedAt: string;
  readonly nameStamp: string | null;
  readonly positionStamp: string | null;
  readonly deletedStamp: string | null;
  readonly deleted: boolean;
  readonly dirty: boolean;
  readonly rejected: boolean;
  readonly acked?: boolean;
  readonly restamped?: boolean;
  readonly importedFrom?: string;
}

export interface Bookmark {
  readonly id: string;
  readonly folderId: string;
  readonly surah: number;
  readonly ayah: number;
  readonly createdAt: string;
  readonly updatedAt: string;
  readonly sourceId: string | null;
  readonly endSurah: number | null;
  readonly endAyah: number | null;
  readonly stamp: string | null;
  readonly deleted: boolean;
  readonly dirty: boolean;
  readonly rejected: boolean;
  readonly acked?: boolean;
  readonly restamped?: boolean;
}

export function isAcked(row: Pick<Bookmark, "acked" | "dirty">): boolean {
  return row.acked ?? !row.dirty;
}

export type BookmarksWireRow =
  | {
      readonly kind: "bookmark.upsert";
      readonly id: string;
      readonly stamp: string | null;
      readonly folderId: string;
      readonly surah: number;
      readonly ayah: number;
      readonly endSurah: number | null;
      readonly endAyah: number | null;
      readonly sourceId: string | null;
      readonly deleted: boolean;
      readonly updatedAt: string;
    }
  | {
      readonly kind: "folder.upsert";
      readonly id: string;
      readonly nameStamp: string | null;
      readonly name: string;
      readonly positionStamp: string | null;
      readonly position: number | null;
      readonly deletedStamp: string | null;
      readonly deleted: boolean;
      readonly updatedAt: string;
    };

export type BookmarkRowStatus = "applied" | "superseded" | "rejected" | "capped";

export interface BookmarkRowResult {
  readonly id: string;
  readonly status: BookmarkRowStatus;
  readonly stamps: Partial<Record<"row" | "name" | "position" | "deleted", string | null>> | null;
}

export interface BookmarksSnapshot {
  readonly folders: readonly BookmarkFolder[];
  readonly bookmarks: readonly Bookmark[];
}

export interface BookmarksPosition {
  readonly since: number;
  readonly after: number;
  readonly base: number;
  readonly sweep: boolean;
  readonly swept: number;
  readonly seen: readonly string[];
}

export interface BookmarksRequest extends BookmarksPosition {
  readonly probe: boolean;
}

export interface BookmarksStored extends BookmarksSnapshot, BookmarksPosition {
  readonly epoch: string | null;
  readonly lastSeenAt: number;
}

export interface BookmarksRound extends BookmarksSnapshot {
  readonly serverTime: number;
  readonly syncEpoch: string | null;
  readonly results: readonly BookmarkRowResult[];
  readonly deletedFolders: readonly FolderTombstone[];
  readonly rev: number;
  readonly latestRev: number;
  readonly more: boolean;
  readonly tombstoneFloor: number;
}

export interface FolderTombstone {
  readonly id: string;
  readonly nameStamp: string | null;
  readonly positionStamp: string | null;
  readonly deletedStamp: string | null;
}

export function verseKeyOf(surah: number, ayah: number): VerseKey {
  return `${surah}:${ayah}`;
}

export function parseVerseKey(key: string): { surah: number; ayah: number } | null {
  const match = /^(\d+):(\d+)$/u.exec(key);
  if (!match) return null;
  return { surah: Number(match[1]), ayah: Number(match[2]) };
}

export function isSingleVerseBookmark(bookmark: Pick<Bookmark, "surah" | "ayah" | "endSurah" | "endAyah">): boolean {
  return (
    (bookmark.endSurah ?? bookmark.surah) === bookmark.surah && (bookmark.endAyah ?? bookmark.ayah) === bookmark.ayah
  );
}

export function rangeKeyOf(bookmark: Pick<Bookmark, "surah" | "ayah" | "endSurah" | "endAyah">): string {
  return `${verseKeyOf(bookmark.surah, bookmark.ayah)}-${verseKeyOf(
    bookmark.endSurah ?? bookmark.surah,
    bookmark.endAyah ?? bookmark.ayah,
  )}`;
}

export function liveKeyOf(bookmark: Pick<Bookmark, "folderId" | "surah" | "ayah" | "endSurah" | "endAyah">): string {
  return `${bookmark.folderId}/${rangeKeyOf(bookmark)}`;
}

export function compareFolders(a: BookmarkFolder, b: BookmarkFolder): number {
  if (a.isDefault !== b.isDefault) return a.isDefault ? -1 : 1;
  const positions = (a.position ?? Number.MAX_SAFE_INTEGER) - (b.position ?? Number.MAX_SAFE_INTEGER);
  if (positions !== 0) return positions;
  return a.name.localeCompare(b.name);
}

function decodeTimestamp(raw: unknown): string | undefined {
  const value = asString(raw);
  return value !== undefined && value.length > 0 ? value : undefined;
}

function stampOrNull(raw: unknown): string | null {
  const value = asString(raw);
  return value !== undefined && value.length > 0 ? value : null;
}

export function decodeBookmarkFolder(raw: unknown): BookmarkFolder | null {
  const obj = asObject(raw);
  if (!obj) return null;
  const id = asString(obj.id);
  const name = asString(obj.name);
  if (id === undefined || id.length !== 36) return null;
  if (name === undefined || name.length === 0 || name.length > FOLDER_NAME_MAX) return null;
  const updatedAt = decodeTimestamp(obj.updatedAt);
  if (updatedAt === undefined) return null;
  return {
    id,
    name,
    isDefault: obj.isDefault === true,
    position: asNumber(obj.position, -1_000_000, 1_000_000) ?? null,
    createdAt: decodeTimestamp(obj.createdAt) ?? updatedAt,
    updatedAt,
    nameStamp: stampOrNull(obj.nameStamp),
    positionStamp: stampOrNull(obj.positionStamp),
    deletedStamp: stampOrNull(obj.deletedStamp),
    deleted: obj.deleted === true,
    dirty: obj.dirty === true,
    rejected: obj.rejected === true,
    ...decodeSyncFlags(obj),
    ...(typeof obj.importedFrom === "string" && { importedFrom: obj.importedFrom }),
  };
}

function decodeSyncFlags(obj: Record<string, unknown>): { acked?: boolean; restamped?: boolean } {
  return {
    ...(typeof obj.acked === "boolean" && { acked: obj.acked }),
    ...(obj.restamped === true && { restamped: true }),
  };
}

function normalizedEnd(surah: number, ayah: number, endSurah: number | undefined, endAyah: number | undefined) {
  if (endSurah === undefined || endAyah === undefined) return { endSurah: null, endAyah: null };
  return endSurah === surah && endAyah === ayah ? { endSurah: null, endAyah: null } : { endSurah, endAyah };
}

function isUuidString(value: unknown): value is string {
  const s = asString(value);
  return s !== undefined && s.length === 36;
}

function decodeCoordinates(obj: Record<string, unknown>): { surah: number; ayah: number } | null {
  const surah = asNumber(obj.surah, SURAH_MIN, SURAH_MAX);
  const ayah = asNumber(obj.ayah, 1, AYAH_MAX);
  if (surah === undefined || ayah === undefined || !Number.isSafeInteger(surah) || !Number.isSafeInteger(ayah)) {
    return null;
  }
  return { surah, ayah };
}

function decodeOptionalRangeEnd(
  obj: Record<string, unknown>,
  surah: number,
  ayah: number,
): { endSurah: number | null; endAyah: number | null } | null {
  const endSurah = asNumber(obj.endSurah, SURAH_MIN, SURAH_MAX);
  const endAyah = asNumber(obj.endAyah, 1, AYAH_MAX);
  if ((endSurah === undefined) !== (endAyah === undefined)) return null;
  return normalizedEnd(surah, ayah, endSurah, endAyah);
}

export function decodeBookmark(raw: unknown): Bookmark | null {
  const obj = asObject(raw);
  if (!obj) return null;
  if (!isUuidString(obj.id) || !isUuidString(obj.folderId)) return null;
  const coords = decodeCoordinates(obj);
  if (coords === null) return null;
  const deleted = obj.deleted === true;
  const updatedAt = decodeTimestamp(obj.updatedAt) ?? (deleted ? "1970-01-01T00:00:00.000Z" : undefined);
  if (updatedAt === undefined) return null;
  const rangeEnd = decodeOptionalRangeEnd(obj, coords.surah, coords.ayah);
  if (rangeEnd === null) return null;
  const sourceId = asString(obj.sourceId);
  return {
    id: obj.id,
    folderId: obj.folderId,
    surah: coords.surah,
    ayah: coords.ayah,
    createdAt: decodeTimestamp(obj.createdAt) ?? updatedAt,
    updatedAt,
    sourceId: sourceId !== undefined && sourceId.length > 0 ? sourceId : null,
    ...rangeEnd,
    stamp: stampOrNull(obj.stamp),
    deleted,
    dirty: obj.dirty === true,
    rejected: obj.rejected === true,
    ...decodeSyncFlags(obj),
  };
}

function decodeFolderTombstone(raw: unknown): FolderTombstone | undefined {
  const obj = asObject(raw);
  const id = asString(obj?.id);
  if (obj === undefined || id === undefined || obj.deleted !== true) return undefined;
  return {
    id,
    nameStamp: stampOrNull(obj.nameStamp),
    positionStamp: stampOrNull(obj.positionStamp),
    deletedStamp: stampOrNull(obj.deletedStamp),
  };
}

export function decodeBookmarksStored(raw: unknown): BookmarksStored | null {
  const obj = asObject(raw);
  if (!obj || !Array.isArray(obj.folders) || !Array.isArray(obj.bookmarks)) return null;
  const bound = Number.MAX_SAFE_INTEGER;
  return {
    folders: asArray(obj.folders, (row) => decodeBookmarkFolder(row) ?? undefined),
    bookmarks: asArray(obj.bookmarks, (row) => decodeBookmark(row) ?? undefined),
    since: asNumber(obj.since, 0, bound) ?? 0,
    after: asNumber(obj.after, -1, bound) ?? -1,
    base: asNumber(obj.base, 0, bound) ?? 0,
    sweep: obj.sweep === true,
    swept: asNumber(obj.swept, 0, bound) ?? 0,
    seen: asArray(obj.seen, asString),
    epoch: stampOrNull(obj.epoch),
    lastSeenAt: asNumber(obj.lastSeenAt, 0, bound) ?? 0,
  };
}

function decodeResult(raw: unknown): BookmarkRowResult | undefined {
  const obj = asObject(raw);
  const id = asString(obj?.id);
  const status = asLiteral<BookmarkRowStatus>(obj?.status, ["applied", "superseded", "rejected", "capped"]);
  if (obj === undefined || id === undefined || status === undefined) return undefined;
  const stamps = asObject(obj.stamps);
  return {
    id,
    status,
    stamps:
      stamps === undefined
        ? null
        : {
            row: stampOrNull(stamps.row),
            name: stampOrNull(stamps.name),
            position: stampOrNull(stamps.position),
            deleted: stampOrNull(stamps.deleted),
          },
  };
}

export function decodeBookmarksRound(raw: unknown): BookmarksRound | null {
  const obj = asObject(raw);
  if (!obj || !Array.isArray(obj.folders) || !Array.isArray(obj.bookmarks)) return null;
  const bound = Number.MAX_SAFE_INTEGER;
  return {
    serverTime: asNumber(obj.serverTime, 0, bound) ?? Date.now(),
    syncEpoch: stampOrNull(obj.syncEpoch),
    results: asArray(obj.results, decodeResult),
    folders: asArray(obj.folders, (row) => decodeBookmarkFolder(row) ?? undefined),
    bookmarks: asArray(obj.bookmarks, (row) => decodeBookmark(row) ?? undefined),
    deletedFolders: asArray(obj.folders, decodeFolderTombstone),
    rev: asNumber(obj.rev, 0, bound) ?? 0,
    latestRev: asNumber(obj.latestRev, 0, bound) ?? 0,
    more: obj.more === true,
    tombstoneFloor: asNumber(obj.tombstoneFloor, 0, bound) ?? 0,
  };
}
