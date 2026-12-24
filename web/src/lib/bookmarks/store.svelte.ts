import { browser } from "$app/env";
import { uniqBy } from "es-toolkit";

import { authClient } from "#lib/auth/auth-client.js";
import { authState } from "#lib/auth/auth-state.svelte.js";
import { deviceIdFor } from "#lib/device/identity.js";
import { fittingCount } from "#lib/storage/data-export-room.js";
import {
  asNumber,
  asObject,
  asString,
  readJSON,
  readRaw,
  removeJSON,
  tryWriteJSON,
  writeRaw,
} from "#lib/storage/index.js";
import { createClock, localClockStorage, type SyncClock } from "#lib/sync/clock.js";
import { newEntityId } from "#lib/sync/ids.js";
import {
  registerDomain,
  unregisterDomain,
  syncEngine,
  SyncPausedError,
  SyncSnapshotTooLargeError,
  type RegisteredSyncDomain,
  type SyncMutation,
  type SyncStatus,
} from "#lib/sync/index.js";
import { compareStamps, mergeBookmark, mergeFolder, type JsonObject } from "#lib/sync/merge.js";
import { mergedDirty } from "#lib/sync/round-status.js";

import { bookmarksDomainFor, createBookmarksDomain, type BookmarkAuthLike } from "./domain";
import {
  DEFAULT_FOLDER_NAME,
  FOLDER_NAME_MAX,
  compareFolders,
  decodeBookmark,
  decodeBookmarkFolder,
  decodeBookmarksStored,
  defaultFolderIdFor,
  isAcked,
  isSingleVerseBookmark,
  liveKeyOf,
  parseVerseKey,
  reimportedFolderId,
  type Bookmark,
  type BookmarkFolder,
  type BookmarkRowResult,
  type BookmarksRequest,
  type BookmarksRound,
  type BookmarksSnapshot,
  type BookmarksStored,
  type BookmarksWireRow,
  type FolderTombstone,
} from "./schema";

export interface SyncEngineLike {
  flush(domain?: string): Promise<void>;
  start(): () => void;
  setStorageDegraded?(on: boolean): void;
  queued?(domain: string): Promise<readonly SyncMutation[]>;
  clear?(domain: string): Promise<void>;
  readonly status: SyncStatus;
}

export interface BookmarksAuthStateLike {
  readonly authenticated: boolean;
  readonly unknown?: boolean;
  readonly user: { readonly id: number } | null;
  notifySessionLost?(): void;
}

export interface BookmarksStoreDeps {
  readonly engine: SyncEngineLike;
  readonly auth: BookmarkAuthLike;
  readonly state?: BookmarksAuthStateLike;
  readonly register?: (domain: RegisteredSyncDomain) => void;
  readonly unregister?: (name: string) => void;
}

export type ToggleResult =
  | { readonly kind: "added"; readonly folder: BookmarkFolder; readonly bookmark: Bookmark }
  | { readonly kind: "removed"; readonly bookmarks: readonly Bookmark[] }
  | { readonly kind: "noop" };

export interface DeletedFolder {
  readonly folder: BookmarkFolder;
  readonly bookmarks: readonly Bookmark[];
}

interface ImportedFolder {
  readonly id: string;
  readonly added: boolean;
}

export interface BookmarkImportCounts {
  readonly folders: number;
  readonly bookmarks: number;
  readonly notKept: number;
}

export interface CachedBookmarks {
  readonly folders: readonly BookmarkFolder[];
  readonly bookmarks: readonly Bookmark[];
}

const LOCAL_OWNER = "local";
const LOCAL_KEY = "easyquran.bookmarks.local";
const LOCAL_VERSION = 3;
const SYNC_PAGE = 200;
const TOMBSTONE_CAP = 500;
const IDLE_ACCOUNT_MS = 180 * 24 * 60 * 60 * 1000;
const FIRST_SYNC_RETRY_MS = 2_000;
const FIRST_SYNC_RETRY_MAX = 3;
const PUSH_ONLY_SINCE = Number.MAX_SAFE_INTEGER;
const EPOCH_ISO = "1970-01-01T00:00:00.000Z";

function cacheKeyFor(ownerId: number): string {
  return `easyquran.bookmarks.user.${ownerId}`;
}

function lastFolderKeyFor(owner: string): string {
  return `easyquran.bookmarks.last-folder.${owner}`;
}

function nowIso(): string {
  return new Date().toISOString();
}

function validFolderName(name: string): string | null {
  const trimmed = name.trim();
  return trimmed.length > 0 && trimmed.length <= FOLDER_NAME_MAX ? trimmed : null;
}

function seedDefault(id: string): BookmarkFolder {
  return {
    id,
    name: DEFAULT_FOLDER_NAME,
    isDefault: true,
    position: null,
    createdAt: EPOCH_ISO,
    updatedAt: EPOCH_ISO,
    nameStamp: null,
    positionStamp: null,
    deletedStamp: null,
    deleted: false,
    dirty: false,
    rejected: false,
  };
}

function lowerOf(result: string | null | undefined, local: string | null): string | null {
  return result !== null && result !== undefined && local !== null && result < local ? result : local;
}

function bookmarkRegisters(row: Bookmark): JsonObject {
  return {
    id: row.id,
    register: {
      stamp: row.stamp,
      value: {
        context: { sourceId: row.sourceId },
        deleted: row.deleted,
        folderId: row.folderId,
        key: `${row.surah}:${row.ayah}-${row.endSurah ?? row.surah}:${row.endAyah ?? row.ayah}`,
      },
    },
  };
}

function mergeBookmarkRow(a: Bookmark, b: Bookmark): Bookmark {
  const merged = mergeBookmark(bookmarkRegisters(a), bookmarkRegisters(b));
  const winner = JSON.stringify(merged) === JSON.stringify(bookmarkRegisters(a)) ? a : b;
  const dirty = mergedDirty({ dirty: a.dirty, stamps: [a.stamp] }, { dirty: b.dirty, stamps: [b.stamp] }, [
    winner.stamp,
  ]);
  return {
    ...winner,
    dirty,
    rejected: a.rejected && b.rejected,
    acked: isAcked(a) || isAcked(b),
    restamped: a.restamped === true || b.restamped === true,
  };
}

function folderRegisters(row: BookmarkFolder): JsonObject {
  return {
    id: row.id,
    isDefault: row.isDefault,
    name: { stamp: row.nameStamp, value: row.name },
    position: { stamp: row.positionStamp, value: row.position },
    deleted: { stamp: row.deletedStamp, value: row.deleted },
  };
}

function folderStamps(row: BookmarkFolder): readonly (string | null)[] {
  return [row.nameStamp, row.positionStamp, row.deletedStamp];
}

function mergeFolderRow(a: BookmarkFolder, b: BookmarkFolder): BookmarkFolder {
  const merged = mergeFolder(folderRegisters(a), folderRegisters(b));
  const register = (name: string) => {
    const pair = asObject(merged[name]);
    return { stamp: asString(pair?.stamp) ?? null, value: pair?.value };
  };
  const nameStamp = register("name").stamp;
  const positionStamp = register("position").stamp;
  const deletedStamp = register("deleted").stamp;
  return {
    ...a,
    name: asString(register("name").value) ?? a.name,
    position: asNumber(register("position").value, -1_000_000, 1_000_000) ?? null,
    deleted: register("deleted").value === true,
    isDefault: a.isDefault || b.isDefault,
    nameStamp,
    positionStamp,
    deletedStamp,
    updatedAt: a.updatedAt > b.updatedAt ? a.updatedAt : b.updatedAt,
    dirty: mergedDirty({ dirty: a.dirty, stamps: folderStamps(a) }, { dirty: b.dirty, stamps: folderStamps(b) }, [
      nameStamp,
      positionStamp,
      deletedStamp,
    ]),
    rejected: a.rejected && b.rejected,
    acked: isAcked(a) || isAcked(b),
    restamped: a.restamped === true || b.restamped === true,
    importedFrom: isAcked(a) || isAcked(b) ? undefined : (a.importedFrom ?? b.importedFrom),
  };
}

function mergeRows<T extends { readonly id: string }>(a: readonly T[], b: readonly T[], merge: (x: T, y: T) => T): T[] {
  const byId = new Map(a.map((row) => [row.id, row]));
  for (const row of b) {
    const mine = byId.get(row.id);
    byId.set(row.id, mine === undefined ? row : merge(mine, row));
  }
  return [...byId.values()];
}

function trimTombstones<T extends { readonly deleted: boolean; readonly dirty: boolean }>(
  rows: readonly T[],
): readonly T[] {
  const spare = rows.filter((row) => row.deleted && !row.dirty);
  if (spare.length <= TOMBSTONE_CAP) return rows;
  const dropped = new Set(spare.slice(0, spare.length - TOMBSTONE_CAP));
  return rows.filter((row) => !dropped.has(row));
}

function isResult(result: BookmarkRowResult): boolean {
  return result.status === "applied" || result.status === "superseded";
}

function markDirty<T extends { readonly dirty: boolean }>(row: T): T {
  return { ...row, dirty: true };
}

function shownFolders(folders: readonly BookmarkFolder[], defaultId: string): readonly BookmarkFolder[] {
  const live = folders.filter((f) => !f.deleted);
  const withDefault = live.some((f) => f.id === defaultId) ? live : [...live, seedDefault(defaultId)];
  return [...withDefault].sort(compareFolders);
}

function deletedFoldersIn(folders: readonly BookmarkFolder[]): ReadonlyMap<string, string | null> {
  return new Map(folders.filter((f) => f.deleted).map((f) => [f.id, f.deletedStamp]));
}

function placedIn(
  row: Bookmark,
  deletedFolders: ReadonlyMap<string, string | null>,
  defaultId: string,
): Bookmark | null {
  if (!deletedFolders.has(row.folderId)) return row;
  const stamp = deletedFolders.get(row.folderId) ?? null;
  if (compareStamps(row.stamp, stamp) <= 0) return null;
  return { ...row, folderId: defaultId };
}

function outranks(a: Bookmark, b: Bookmark): boolean {
  const order = compareStamps(a.stamp, b.stamp);
  if (order !== 0) return order > 0;
  return a.updatedAt > b.updatedAt;
}

function shownBookmarks(
  folders: readonly BookmarkFolder[],
  rows: readonly Bookmark[],
  defaultId: string,
): readonly Bookmark[] {
  const deletedFolders = deletedFoldersIn(folders);
  const byKey = new Map<string, Bookmark>();
  for (const stored of rows) {
    if (stored.deleted) continue;
    const row = placedIn(stored, deletedFolders, defaultId);
    if (row === null) continue;
    const key = liveKeyOf(row);
    const prev = byKey.get(key);
    if (prev === undefined || outranks(row, prev)) byKey.set(key, row);
  }
  return [...byKey.values()].sort((a, b) => (a.updatedAt > b.updatedAt ? -1 : 1));
}

export class BookmarksStore {
  readonly #engine: SyncEngineLike;
  readonly #auth: BookmarkAuthLike;
  readonly #state: BookmarksAuthStateLike;
  readonly #register: (domain: RegisteredSyncDomain) => void;
  readonly #unregister: (name: string) => void;

  #folders = $state.raw<readonly BookmarkFolder[]>([]);
  #bookmarks = $state.raw<readonly Bookmark[]>([]);
  #owner = $state<string>(LOCAL_OWNER);
  #lastFolder = $state<string | null>(null);
  #syncedAt = $state<number | null>(null);
  #storageFailed = $state(false);
  #rejected = $state(0);
  #capped = $state(0);
  #updateRequired = $state(false);
  #suspended = $state(false);
  #hydrated = false;
  #generation = 0;
  #registered: string | null = null;
  #firstSyncRetryTimer: ReturnType<typeof setTimeout> | null = null;
  #firstSyncRetries = 0;
  #mergeListeners = new Set<(count: number) => void>();
  #since = 0;
  #after = -1;
  #base = 0;
  #sweep = false;
  #swept = 0;
  #seen: readonly string[] = [];
  #epoch: string | null = null;
  #clock: SyncClock | null = null;
  #cappedIds = new Set<string>();
  #pushOnly = false;
  #pruned = false;
  readonly #heldBy = new WeakMap<object, string>();

  constructor(deps: BookmarksStoreDeps) {
    this.#engine = deps.engine;
    this.#auth = deps.auth;
    this.#state = deps.state ?? authState;
    this.#register = deps.register ?? registerDomain;
    this.#unregister = deps.unregister ?? unregisterDomain;
  }

  get authed(): boolean {
    return !this.#suspended && this.#owner !== LOCAL_OWNER;
  }

  get defaultFolderId(): string {
    return this.#defaultIdFor(this.#owner);
  }

  get folders(): readonly BookmarkFolder[] {
    return shownFolders(this.#folders, this.defaultFolderId);
  }

  get bookmarks(): readonly Bookmark[] {
    return shownBookmarks(this.#folders, this.#bookmarks, this.defaultFolderId);
  }

  cachedFor(ownerId: number): CachedBookmarks | null {
    const stored = decodeBookmarksStored(readJSON(cacheKeyFor(ownerId)));
    if (stored === null) return null;
    const defaultId = this.#defaultIdFor(String(ownerId));
    return {
      folders: shownFolders(stored.folders, defaultId),
      bookmarks: shownBookmarks(stored.folders, stored.bookmarks, defaultId),
    };
  }

  #deletedFolders(): ReadonlyMap<string, string | null> {
    return deletedFoldersIn(this.#folders);
  }

  #placed(row: Bookmark, deletedFolders: ReadonlyMap<string, string | null>): Bookmark | null {
    return placedIn(row, deletedFolders, this.defaultFolderId);
  }

  get targetFolder(): BookmarkFolder {
    const folders = this.folders;
    const last = this.#lastFolder;
    return (
      folders.find((f) => f.id === last) ??
      folders.find((f) => f.isDefault) ??
      folders[0] ??
      seedDefault(this.defaultFolderId)
    );
  }

  get pending(): number {
    if (this.#accountId() === null) return 0;
    return [...this.#folders, ...this.#bookmarks].filter((row) => row.dirty && !row.rejected).length;
  }

  get unsyncedCount(): number {
    if (this.#owner === LOCAL_OWNER) return 0;
    return [...this.#folders, ...this.#bookmarks].filter((row) => row.dirty).length;
  }

  get status(): SyncStatus {
    return { ...this.#engine.status, pending: this.pending };
  }

  get syncedAt(): number | null {
    return this.#syncedAt;
  }

  get storageFailed(): boolean {
    return this.#storageFailed;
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

  folderById(id: string): BookmarkFolder | undefined {
    return this.folders.find((folder) => folder.id === id);
  }

  bookmarksIn(folderId: string): readonly Bookmark[] {
    return this.bookmarks.filter((b) => b.folderId === folderId);
  }

  countIn(folderId: string): number {
    return this.bookmarksIn(folderId).length;
  }

  rowsFor(surah: number, ayah: number): readonly Bookmark[] {
    return this.bookmarks.filter((b) => isSingleVerseBookmark(b) && b.surah === surah && b.ayah === ayah);
  }

  isBookmarked(surah: number, ayah: number): boolean {
    return this.rowsFor(surah, ayah).length > 0;
  }

  isMarkedKey(key: string): boolean {
    const coords = parseVerseKey(key);
    return coords !== null && this.isBookmarked(coords.surah, coords.ayah);
  }

  foldersOf(surah: number, ayah: number): ReadonlySet<string> {
    return new Set(this.rowsFor(surah, ayah).map((b) => b.folderId));
  }

  isRangeMarked(surah: number, ayah: number, endSurah: number, endAyah: number): boolean {
    return this.bookmarks.some(
      (b) =>
        b.surah === surah &&
        b.ayah === ayah &&
        (b.endSurah ?? b.surah) === endSurah &&
        (b.endAyah ?? b.ayah) === endAyah,
    );
  }

  onMerged(fn: (count: number) => void): () => void {
    this.#mergeListeners.add(fn);
    return () => this.#mergeListeners.delete(fn);
  }

  toggle(surah: number, ayah: number, sourceId: string | null = null): ToggleResult {
    if (this.#suspended) return { kind: "noop" };
    this.#syncOwner();
    const existing = this.rowsFor(surah, ayah);
    if (existing.length > 0) {
      this.#deleteWhere((row) => isSingleVerseBookmark(row) && row.surah === surah && row.ayah === ayah);
      return { kind: "removed", bookmarks: existing.map((row) => this.#hold(row)) };
    }
    const folder = this.targetFolder;
    const bookmark = this.#addBookmark({
      folderId: folder.id,
      surah,
      ayah,
      endSurah: null,
      endAyah: null,
      sourceId,
    });
    return { kind: "added", folder, bookmark };
  }

  toggleVerse(key: string, sourceId: string | null = null): ToggleResult {
    const coords = parseVerseKey(key);
    if (coords === null) return { kind: "noop" };
    return this.toggle(coords.surah, coords.ayah, sourceId);
  }

  setInFolder(surah: number, ayah: number, folderId: string, on: boolean, sourceId: string | null = null): void {
    if (this.#suspended || this.folderById(folderId) === undefined) return;
    this.#syncOwner();
    const row = this.rowsFor(surah, ayah).find((b) => b.folderId === folderId);
    if (on && row === undefined) {
      this.#addBookmark({ folderId, surah, ayah, endSurah: null, endAyah: null, sourceId });
      this.#rememberFolder(folderId);
    } else if (!on && row !== undefined) {
      this.#deleteWhere(
        (b) => isSingleVerseBookmark(b) && b.surah === surah && b.ayah === ayah && b.folderId === folderId,
      );
    }
  }

  toggleRange(surah: number, ayah: number, endSurah: number, endAyah: number): void {
    if (this.#suspended) return;
    this.#syncOwner();
    if (this.isRangeMarked(surah, ayah, endSurah, endAyah)) {
      this.#deleteWhere(
        (b) =>
          b.surah === surah &&
          b.ayah === ayah &&
          (b.endSurah ?? b.surah) === endSurah &&
          (b.endAyah ?? b.ayah) === endAyah,
      );
      return;
    }
    this.#addBookmark({
      folderId: this.defaultFolderId,
      surah,
      ayah,
      endSurah,
      endAyah,
      sourceId: null,
    });
  }

  remove(bookmarkId: string): Bookmark | null {
    if (this.#suspended) return null;
    this.#syncOwner();
    const row = this.bookmarks.find((b) => b.id === bookmarkId);
    if (row === undefined) return null;
    const key = liveKeyOf(row);
    this.#deleteWhere((b) => liveKeyOf(b) === key);
    return this.#hold(row);
  }

  removeMany(bookmarkIds: readonly string[]): Bookmark[] {
    if (this.#suspended) return [];
    const removed: Bookmark[] = [];
    for (const id of new Set(bookmarkIds)) {
      const row = this.remove(id);
      if (row !== null) removed.push(row);
    }
    return removed;
  }

  moveMany(bookmarkIds: readonly string[], folderId: string): Bookmark[] {
    if (this.#suspended || this.folderById(folderId) === undefined) return [];
    this.#syncOwner();
    const before: Bookmark[] = [];
    for (const id of new Set(bookmarkIds)) {
      const row = this.bookmarks.find((b) => b.id === id);
      if (row === undefined || row.folderId === folderId) continue;
      before.push(this.#hold(row));
      this.moveToFolder(row.id, folderId);
    }
    return before;
  }

  restore(rows: readonly Bookmark[]): void {
    if (this.#suspended) return;
    this.#syncOwner();
    for (const row of rows) {
      if (this.#heldHere(row)) this.#putBookmark({ ...row, deleted: false, updatedAt: nowIso() });
    }
  }

  moveToFolder(bookmarkId: string, folderId: string): void {
    if (this.#suspended) return;
    this.#syncOwner();
    const row = this.bookmarks.find((b) => b.id === bookmarkId);
    if (row === undefined || row.folderId === folderId || this.folderById(folderId) === undefined) {
      return;
    }
    const twin = this.bookmarks.find(
      (b) => b.folderId === folderId && liveKeyOf({ ...row, folderId }) === liveKeyOf(b),
    );
    if (twin !== undefined) this.#deleteBookmark(row.id);
    else this.#putBookmark({ ...row, folderId, updatedAt: nowIso() });
    this.#rememberFolder(folderId);
  }

  createFolder(name: string): BookmarkFolder | null {
    const trimmed = validFolderName(name);
    if (trimmed === null || this.#suspended) return null;
    this.#syncOwner();
    const now = nowIso();
    const folder: BookmarkFolder = {
      id: newEntityId(),
      name: trimmed,
      isDefault: false,
      position: null,
      createdAt: now,
      updatedAt: now,
      nameStamp: null,
      positionStamp: null,
      deletedStamp: null,
      deleted: false,
      dirty: false,
      rejected: false,
      acked: false,
    };
    this.#putFolder(folder);
    return folder;
  }

  renameFolder(id: string, name: string): void {
    const trimmed = validFolderName(name);
    const folder = this.folderById(id);
    if (trimmed === null || folder === undefined || folder.name === trimmed) return;
    this.#putFolder({ ...folder, name: trimmed, updatedAt: nowIso() });
  }

  setFolderPosition(id: string, position: number | null): void {
    const folder = this.folderById(id);
    if (folder === undefined || folder.position === position) return;
    this.#putFolder({ ...folder, position, updatedAt: nowIso() });
  }

  deleteFolder(id: string): DeletedFolder | null {
    if (this.#suspended) return null;
    this.#syncOwner();
    const folder = this.folderById(id);
    if (folder === undefined || folder.isDefault) return null;
    const bookmarks = this.bookmarksIn(id);
    if (this.#accountId() === null) {
      this.#folders = this.#folders.filter((f) => f.id !== id);
      this.#bookmarks = this.#bookmarks.filter((b) => b.folderId !== id);
      this.#writeLocal();
    } else {
      this.#putFolder({ ...folder, deleted: true, updatedAt: nowIso() });
    }
    if (this.#lastFolder === id) this.#rememberFolder(null);
    return this.#hold({ folder, bookmarks: bookmarks.map((row) => this.#hold(row)) });
  }

  restoreFolder(deleted: DeletedFolder): void {
    if (this.#suspended) return;
    this.#syncOwner();
    if (!this.#heldHere(deleted)) return;
    this.#putFolder({ ...deleted.folder, deleted: false, updatedAt: nowIso() });
    this.restore(deleted.bookmarks);
  }

  importRows(incomingFolders: readonly BookmarkFolder[], incomingBookmarks: readonly Bookmark[]): BookmarkImportCounts {
    if (this.#suspended) return { folders: 0, bookmarks: 0, notKept: 0 };
    this.#syncOwner();
    let folders = 0;
    const renumbered = new Map<string, string>();
    for (const folder of incomingFolders) {
      const imported = this.#importFolder(folder);
      if (imported === null) continue;
      renumbered.set(folder.id, imported.id);
      if (imported.added) folders += 1;
    }
    const candidates = incomingBookmarks
      .map((row) => this.#importCandidate(row, renumbered.get(row.folderId) ?? row.folderId))
      .filter((row) => row !== null);
    const fresh = uniqBy(candidates, (row) => liveKeyOf(row));
    const fitting = fresh.slice(0, fittingCount(fresh));
    for (const row of fitting) this.#putBookmark(row);
    return { folders, bookmarks: fitting.length, notKept: fresh.length - fitting.length };
  }

  #importFolder(folder: BookmarkFolder): ImportedFolder | null {
    const name = validFolderName(folder.name);
    if (folder.isDefault || name === null) return null;
    const derived = reimportedFolderId(this.#owner, folder.id);
    const held = (id: string): BookmarkFolder | undefined => this.#folders.find((f) => f.id === id);
    if (held(folder.id)?.deleted === false) return null;
    if (held(derived)?.deleted === false) return { id: derived, added: false };
    const id = [folder.id, derived].find((candidate) => held(candidate) === undefined) ?? newEntityId();
    this.#putFolder({
      ...folder,
      id,
      name,
      position: null,
      deleted: false,
      nameStamp: null,
      positionStamp: null,
      deletedStamp: this.#clock?.stamp() ?? null,
      updatedAt: nowIso(),
      dirty: false,
      rejected: false,
      acked: false,
      restamped: false,
      importedFrom: folder.id,
    });
    if (folder.position !== null) this.setFolderPosition(id, folder.position);
    return { id, added: true };
  }

  #importCandidate(row: Bookmark, folderId: string): Bookmark | null {
    const deletedFolders = this.#deletedFolders();
    const shown = (b: Bookmark): boolean => !b.deleted && this.#placed(b, deletedFolders) !== null;
    const known = this.#bookmarks.find((b) => b.id === row.id);
    if (known !== undefined && shown(known)) return null;
    const target = this.#folders.find((f) => f.id === folderId && !f.deleted);
    const candidate: Bookmark = {
      ...row,
      // why: the server ignores writes to the id of a row deleted over 24 hours ago, so a kept id loses the import.
      id: newEntityId(),
      folderId: target?.id ?? this.defaultFolderId,
      stamp: null,
      deleted: false,
      dirty: false,
      rejected: false,
      acked: false,
      restamped: false,
      updatedAt: nowIso(),
    };
    if (this.#bookmarks.some((b) => shown(b) && liveKeyOf(b) === liveKeyOf(candidate))) return null;
    return candidate;
  }

  hydrate(): void {
    if (!browser || this.#hydrated) return;
    this.#hydrated = true;
    this.#load(this.#resolveOwner());
    this.onAuthChanged();
    window.addEventListener("storage", (event) => {
      if (event.key === LOCAL_KEY && this.#owner === LOCAL_OWNER) this.#load(LOCAL_OWNER);
      const ownerId = this.#accountId();
      if (ownerId !== null && event.key === cacheKeyFor(ownerId)) this.#mergeStored();
    });
  }

  onAuthChanged(): void {
    if (!this.#hydrated) return;
    this.#suspended = false;
    this.#syncOwner();
    if (!this.#pruned && this.#state.unknown !== true) {
      this.#pruned = true;
      this.#pruneIdleAccounts();
    }
    const ownerId = this.#accountId();
    if (ownerId !== null) void this.#beginSync(ownerId);
  }

  suspendAuth(): void {
    this.#suspended = true;
    this.#unregisterCurrent();
  }

  dirtyRows(): readonly BookmarksWireRow[] {
    const ready = <T extends { id: string; dirty: boolean; rejected: boolean }>(rows: readonly T[]): T[] => {
      const dirty = rows.filter((row) => row.dirty && !row.rejected);
      return [
        ...dirty.filter((row) => !this.#cappedIds.has(row.id)),
        ...dirty.filter((row) => this.#cappedIds.has(row.id)),
      ];
    };
    const folders: BookmarksWireRow[] = ready(this.#folders).map((f) => ({
      kind: "folder.upsert",
      id: f.id,
      nameStamp: f.nameStamp,
      name: f.name,
      positionStamp: f.positionStamp,
      position: f.position,
      deletedStamp: f.deletedStamp,
      deleted: f.deleted,
      updatedAt: f.updatedAt,
    }));
    const bookmarks: BookmarksWireRow[] = ready(this.#bookmarks).map((b) => ({
      kind: "bookmark.upsert",
      id: b.id,
      stamp: b.stamp,
      folderId: b.folderId,
      surah: b.surah,
      ayah: b.ayah,
      endSurah: b.endSurah,
      endAyah: b.endAyah,
      sourceId: b.sourceId,
      deleted: b.deleted,
      updatedAt: b.updatedAt,
    }));
    return [...folders, ...bookmarks].slice(0, SYNC_PAGE);
  }

  request(sent: readonly BookmarksWireRow[]): BookmarksRequest {
    const position = {
      since: this.#since,
      after: this.#after,
      base: this.#base,
      sweep: this.#sweep,
      swept: this.#swept,
      seen: this.#seen,
    };
    if (this.#pushOnly && sent.length > 0) return { ...position, since: PUSH_ONLY_SINCE, after: -1, probe: true };
    return { ...position, probe: false };
  }

  applyRound(round: BookmarksRound, sent: readonly BookmarksWireRow[], request = this.request(sent)) {
    this.#clock?.onServerTime(round.serverTime);
    const prevEpoch = this.#epoch;
    this.#mergeStored();

    const folders = new Map(this.#folders.map((f) => [f.id, f]));
    const marks = new Map(this.#bookmarks.map((b) => [b.id, b]));
    const restamped = this.#applyRoundResults(round.results, sent, folders, marks);
    const progressed = round.results.some(isResult);
    const more = request.probe
      ? this.#applyPush(progressed, folders, marks)
      : this.#applyPage(prevEpoch, request, round, folders, marks);

    this.#folders = trimTombstones([...folders.values()]);
    this.#bookmarks = trimTombstones([...marks.values()]);
    this.#writeCache();

    const moreDirty = sent.length >= SYNC_PAGE && progressed && this.dirtyRows().length > 0;
    return { more: more || restamped || moreDirty };
  }

  #applyPush(progressed: boolean, folders: Map<string, BookmarkFolder>, marks: Map<string, Bookmark>): boolean {
    this.#pushOnly =
      progressed &&
      [...folders.values(), ...marks.values()].some(
        (row) => row.dirty && !row.rejected && !this.#cappedIds.has(row.id),
      );
    return progressed;
  }

  #applyPage(
    prevEpoch: string | null,
    request: BookmarksRequest,
    round: BookmarksRound,
    folders: Map<string, BookmarkFolder>,
    marks: Map<string, Bookmark>,
  ): boolean {
    this.#pushOnly = false;
    this.#syncedAt = Date.now();
    if (request.swept !== this.#swept) return true;

    const { restored, belowFloor } = this.#classifyReset(prevEpoch, request, round);
    this.#mergeRoundRows(round, folders, marks);
    this.#epoch = round.syncEpoch ?? this.#epoch;
    if (restored) this.#markAllDirty(folders, marks);
    if (restored || belowFloor) {
      this.#moveCursor(0, -1);
      return true;
    }
    if (request.since > 0) {
      this.#moveCursor(round.rev, -1);
      return round.more;
    }

    const fresh = request.after < 0;
    const base = fresh ? round.latestRev : request.base;
    const sweep = fresh || request.sweep;
    const seen = this.#seenThrough(fresh ? [] : request.seen, round, folders, marks);
    if (round.more) {
      this.#moveCursor(0, round.rev);
      this.#base = base;
      this.#sweep = sweep;
      this.#seen = sweep ? [...seen] : [];
      return true;
    }
    if (sweep) this.#dropUnseen(seen, folders, marks);
    this.#moveCursor(base, -1);
    return base < round.latestRev;
  }

  #classifyReset(
    prevEpoch: string | null,
    request: BookmarksRequest,
    round: BookmarksRound,
  ): { restored: boolean; belowFloor: boolean } {
    const prevChanged = prevEpoch !== null && round.syncEpoch !== prevEpoch;
    const currChanged = this.#epoch !== null && round.syncEpoch !== this.#epoch;
    const aheadOfServer = request.since > round.latestRev;
    const resumedBelow = request.since === 0 && request.after >= 0 && round.tombstoneFloor > request.base;
    return {
      restored: prevChanged || currChanged || aheadOfServer,
      belowFloor: resumedBelow || (request.since > 0 && request.since < round.tombstoneFloor),
    };
  }

  #moveCursor(since: number, after: number): void {
    this.#since = since;
    this.#after = after;
    this.#base = 0;
    this.#sweep = false;
    this.#seen = [];
  }

  #applyRoundResults(
    results: readonly BookmarkRowResult[],
    sent: readonly BookmarksWireRow[],
    folders: Map<string, BookmarkFolder>,
    marks: Map<string, Bookmark>,
  ): boolean {
    const sentById = new Map(sent.map((row) => [row.id, row]));
    const bookmarksFirst = [
      ...results.filter((r) => sentById.get(r.id)?.kind === "bookmark.upsert"),
      ...results.filter((r) => sentById.get(r.id)?.kind === "folder.upsert"),
    ];
    let restamped = false;
    for (const result of bookmarksFirst) {
      if (this.#applyResult(result, sentById.get(result.id), folders, marks)) restamped = true;
    }
    this.#rejected = [...folders.values(), ...marks.values()].filter((r) => r.rejected).length;
    this.#capped = this.#cappedIds.size;
    return restamped;
  }

  #mergeRoundRows(round: BookmarksRound, folders: Map<string, BookmarkFolder>, marks: Map<string, Bookmark>): void {
    for (const pulled of round.folders) {
      this.#clock?.observe(pulled.nameStamp);
      this.#clock?.observe(pulled.positionStamp);
      this.#clock?.observe(pulled.deletedStamp);
      const row = { ...pulled, acked: true };
      const mine = folders.get(row.id);
      folders.set(row.id, mine === undefined ? row : mergeFolderRow(mine, row));
    }
    for (const tombstone of round.deletedFolders) this.#applyFolderTombstone(tombstone, folders);
    for (const pulled of round.bookmarks) {
      this.#clock?.observe(pulled.stamp);
      const row = { ...pulled, acked: true };
      const mine = marks.get(row.id);
      marks.set(row.id, mine === undefined ? row : mergeBookmarkRow(mine, row));
    }
  }

  #markAllDirty(folders: Map<string, BookmarkFolder>, marks: Map<string, Bookmark>): void {
    for (const [id, row] of folders) folders.set(id, markDirty(row));
    for (const [id, row] of marks) marks.set(id, markDirty(row));
  }

  #seenThrough(
    previous: readonly string[],
    round: BookmarksRound,
    folders: ReadonlyMap<string, BookmarkFolder>,
    marks: ReadonlyMap<string, Bookmark>,
  ): Set<string> {
    const seen = new Set(previous);
    for (const row of [...round.folders, ...round.deletedFolders, ...round.bookmarks]) seen.add(row.id);
    const owners = new Map<string, string>();
    for (const row of marks.values()) {
      if (!row.deleted && seen.has(row.id)) owners.set(liveKeyOf(row), row.id);
    }
    for (const row of round.bookmarks) owners.set(liveKeyOf(row), row.id);
    for (const result of round.results) {
      if (result.status !== "applied") continue;
      const mark = marks.get(result.id);
      if (folders.has(result.id) || (mark !== undefined && !owners.has(liveKeyOf(mark)))) seen.add(result.id);
    }
    for (const row of marks.values()) {
      const owner = owners.get(liveKeyOf(row));
      if (owner !== undefined && owner !== row.id) seen.delete(row.id);
    }
    return seen;
  }

  #dropUnseen(seen: ReadonlySet<string>, folders: Map<string, BookmarkFolder>, marks: Map<string, Bookmark>): void {
    const unseen = (row: { id: string; dirty: boolean; deleted: boolean }): boolean =>
      !row.dirty && !row.deleted && !seen.has(row.id);
    for (const [id, row] of folders) {
      if (id !== this.defaultFolderId && unseen(row)) folders.delete(id);
    }
    for (const [id, row] of marks) {
      if (unseen(row)) marks.delete(id);
    }
    this.#swept += 1;
  }

  #applyResult(
    result: BookmarkRowResult,
    sent: BookmarksWireRow | undefined,
    folders: Map<string, BookmarkFolder>,
    marks: Map<string, Bookmark>,
  ): boolean {
    if (sent === undefined) return false;
    this.#cappedIds.delete(result.id);
    if (result.status === "capped") {
      this.#cappedIds.add(result.id);
      return false;
    }
    if (sent.kind === "bookmark.upsert") return this.#applyBookmarkResult(result, sent.stamp, marks);
    return this.#applyFolderResult(result, sent, folders, marks);
  }

  #applyBookmarkResult(result: BookmarkRowResult, sentStamp: string | null, marks: Map<string, Bookmark>): boolean {
    const current = marks.get(result.id);
    if (current === undefined) return false;
    const stored = isResult(result) && result.stamps !== null;
    const mine = stored ? { ...current, acked: true, restamped: false } : current;
    marks.set(mine.id, mine);
    if (mine.stamp !== sentStamp) return false;
    if (result.status === "rejected") {
      marks.set(mine.id, { ...mine, rejected: true });
    } else if (result.stamps !== null) {
      marks.set(mine.id, { ...mine, stamp: lowerOf(result.stamps.row, mine.stamp), dirty: false, rejected: false });
    } else if (mine.deleted || isAcked(mine) || mine.restamped === true) {
      marks.delete(mine.id);
    } else {
      marks.set(mine.id, { ...mine, stamp: this.#clock?.stamp() ?? mine.stamp, dirty: true, restamped: true });
      return true;
    }
    return false;
  }

  #applyFolderResult(
    result: BookmarkRowResult,
    sent: Extract<BookmarksWireRow, { kind: "folder.upsert" }>,
    folders: Map<string, BookmarkFolder>,
    marks: Map<string, Bookmark>,
  ): boolean {
    const current = folders.get(result.id);
    if (current === undefined) return false;
    const stored = isResult(result) && result.stamps !== null;
    const mine = stored ? { ...current, acked: true, restamped: false, importedFrom: undefined } : current;
    folders.set(mine.id, mine);
    const unchanged =
      mine.nameStamp === sent.nameStamp &&
      mine.positionStamp === sent.positionStamp &&
      mine.deletedStamp === sent.deletedStamp;
    if (!unchanged) return false;
    if (result.status === "rejected") {
      folders.set(mine.id, { ...mine, rejected: true });
    } else if (result.stamps !== null) {
      folders.set(mine.id, {
        ...mine,
        nameStamp: lowerOf(result.stamps.name, mine.nameStamp),
        positionStamp: lowerOf(result.stamps.position, mine.positionStamp),
        deletedStamp: lowerOf(result.stamps.deleted, mine.deletedStamp),
        dirty: false,
        rejected: false,
      });
    } else if (mine.importedFrom !== undefined && !mine.deleted && !isAcked(mine)) {
      this.#rekeyImported(mine, mine.importedFrom, folders, marks);
      return true;
    } else if (mine.deleted || isAcked(mine) || mine.restamped === true) {
      this.#dropFolder(mine, folders, marks);
    } else {
      this.#restampFolder(mine, folders, marks);
      return true;
    }
    return false;
  }

  #restampFolder(folder: BookmarkFolder, folders: Map<string, BookmarkFolder>, marks: Map<string, Bookmark>): void {
    const stamp = this.#clock?.stamp() ?? folder.nameStamp;
    folders.set(folder.id, {
      ...folder,
      nameStamp: stamp,
      positionStamp: folder.positionStamp === null ? null : stamp,
      deletedStamp: folder.deletedStamp === null ? null : stamp,
      dirty: true,
      restamped: true,
    });
    for (const [id, row] of marks) {
      if (row.folderId !== folder.id || row.deleted) continue;
      marks.set(id, { ...row, stamp: this.#clock?.stamp() ?? row.stamp, dirty: true });
    }
  }

  #rekeyImported(
    folder: BookmarkFolder,
    backupId: string,
    folders: Map<string, BookmarkFolder>,
    marks: Map<string, Bookmark>,
  ): void {
    const derived = reimportedFolderId(this.#owner, backupId);
    const reusable = folder.id === backupId && !folders.has(derived);
    const id = reusable ? derived : newEntityId();
    const stamp = this.#clock?.stamp() ?? folder.nameStamp;
    folders.delete(folder.id);
    folders.set(id, {
      ...folder,
      id,
      nameStamp: stamp,
      positionStamp: folder.positionStamp === null ? null : stamp,
      deletedStamp: null,
      dirty: true,
      importedFrom: reusable ? backupId : undefined,
    });
    for (const [key, row] of marks) {
      if (row.folderId !== folder.id || row.deleted) continue;
      marks.set(key, { ...row, folderId: id, stamp: this.#clock?.stamp() ?? row.stamp, dirty: true });
    }
  }

  #dropFolder(folder: BookmarkFolder, folders: Map<string, BookmarkFolder>, marks: Map<string, Bookmark>): void {
    folders.delete(folder.id);
    for (const [id, row] of marks) {
      if (row.folderId !== folder.id) continue;
      const diesWithFolder = folder.deleted && compareStamps(row.stamp, folder.deletedStamp) <= 0;
      if (diesWithFolder || (isAcked(folder) && !row.dirty)) marks.delete(id);
      else marks.set(id, { ...row, folderId: this.defaultFolderId });
    }
  }

  #applyFolderTombstone(tombstone: FolderTombstone, folders: Map<string, BookmarkFolder>): void {
    this.#clock?.observe(tombstone.deletedStamp);
    const mine = folders.get(tombstone.id);
    if (mine === undefined) return;
    if (compareStamps(mine.deletedStamp, tombstone.deletedStamp) > 0) return;
    folders.set(tombstone.id, {
      ...mine,
      acked: true,
      deleted: true,
      deletedStamp: tombstone.deletedStamp,
      nameStamp: tombstone.nameStamp ?? mine.nameStamp,
      positionStamp: tombstone.positionStamp ?? mine.positionStamp,
    });
  }

  #addBookmark(input: {
    folderId: string;
    surah: number;
    ayah: number;
    endSurah: number | null;
    endAyah: number | null;
    sourceId: string | null;
  }): Bookmark {
    const now = nowIso();
    const bookmark: Bookmark = {
      id: newEntityId(),
      folderId: input.folderId,
      surah: input.surah,
      ayah: input.ayah,
      endSurah: input.endSurah,
      endAyah: input.endAyah,
      sourceId: input.sourceId,
      createdAt: now,
      updatedAt: now,
      stamp: null,
      deleted: false,
      dirty: false,
      rejected: false,
      acked: false,
    };
    this.#putBookmark(bookmark);
    return bookmark;
  }

  #hold<T extends object>(value: T): T {
    this.#heldBy.set(value, this.#owner);
    return value;
  }

  #heldHere(value: object): boolean {
    return (this.#heldBy.get(value) ?? this.#owner) === this.#owner;
  }

  #deleteWhere(match: (row: Bookmark) => boolean): void {
    const deletedFolders = this.#deletedFolders();
    const ids = this.#bookmarks
      .filter((row) => !row.deleted && match(this.#placed(row, deletedFolders) ?? row))
      .map((row) => row.id);
    for (const id of ids) this.#deleteBookmark(id);
  }

  #putBookmark(row: Bookmark): void {
    if (this.#suspended) return;
    if (this.#accountId() === null) {
      this.#bookmarks = [...this.#bookmarks.filter((b) => b.id !== row.id && liveKeyOf(b) !== liveKeyOf(row)), row];
      this.#writeLocal();
      return;
    }
    const prev = this.#bookmarks.find((b) => b.id === row.id);
    this.#clock?.observe(prev?.stamp ?? null);
    this.#clock?.observe(row.stamp);
    const stamped: Bookmark = {
      ...row,
      stamp: this.#clock?.stamp() ?? row.stamp,
      dirty: true,
      rejected: false,
      acked: prev === undefined ? row.acked : isAcked(prev),
      restamped: prev?.restamped,
    };
    this.#bookmarks = [...this.#bookmarks.filter((b) => b.id !== row.id), stamped];
    this.#afterAccountWrite();
  }

  #deleteBookmark(id: string): void {
    if (this.#suspended) return;
    if (this.#accountId() === null) {
      this.#bookmarks = this.#bookmarks.filter((b) => b.id !== id);
      this.#writeLocal();
      return;
    }
    const row = this.#bookmarks.find((b) => b.id === id);
    if (row === undefined) return;
    this.#putBookmark({ ...row, deleted: true, updatedAt: nowIso() });
  }

  #putFolder(folder: BookmarkFolder): void {
    if (this.#suspended) return;
    if (this.#accountId() === null) {
      this.#folders = [...this.#folders.filter((f) => f.id !== folder.id), folder];
      this.#writeLocal();
      return;
    }
    const prev = this.#folders.find((f) => f.id === folder.id);
    for (const row of [prev, folder]) {
      if (row === undefined) continue;
      for (const seen of folderStamps(row)) this.#clock?.observe(seen);
    }
    const next = (changed: boolean, stamp: string | null): string | null =>
      changed ? (this.#clock?.stamp() ?? stamp) : stamp;
    const stamped: BookmarkFolder = {
      ...folder,
      nameStamp: next(prev === undefined || prev.name !== folder.name, folder.nameStamp),
      positionStamp: next(prev !== undefined && prev.position !== folder.position, folder.positionStamp),
      deletedStamp: next(prev !== undefined && prev.deleted !== folder.deleted, folder.deletedStamp),
      dirty: true,
      rejected: false,
      acked: prev === undefined ? folder.acked : isAcked(prev),
      restamped: prev?.restamped,
    };
    this.#folders = [...this.#folders.filter((f) => f.id !== folder.id), stamped];
    this.#afterAccountWrite();
  }

  #afterAccountWrite(): void {
    const ownerId = this.#accountId();
    if (ownerId !== null && this.#sweptElsewhere(ownerId)) this.#mergeStored();
    this.#writeCache();
    if (ownerId === null || this.#registered !== bookmarksDomainFor(ownerId)) return;
    void this.#engine.flush(bookmarksDomainFor(ownerId)).catch(() => undefined);
  }

  #rememberFolder(id: string | null): void {
    this.#lastFolder = id;
    writeRaw("local", lastFolderKeyFor(this.#owner), id ?? "");
  }

  #defaultIdFor(owner: string): string {
    return owner === LOCAL_OWNER ? defaultFolderIdFor("local") : defaultFolderIdFor(Number(owner));
  }

  #resolveOwner(): string {
    if (this.#state.authenticated && this.#state.user !== null) return String(this.#state.user.id);
    return LOCAL_OWNER;
  }

  #accountId(): number | null {
    if (this.#suspended || this.#owner === LOCAL_OWNER) return null;
    const id = Number(this.#owner);
    return Number.isSafeInteger(id) && id > 0 ? id : null;
  }

  #syncOwner(): void {
    if (!this.#hydrated) return;
    const next = this.#resolveOwner();
    if (next === this.#owner) return;
    const absorbing = this.#owner === LOCAL_OWNER && next !== LOCAL_OWNER;
    const local = absorbing ? { folders: this.#folders, bookmarks: this.#bookmarks } : null;
    this.#load(next);
    if (local !== null) this.#absorb(local);
  }

  #resetOwnerState(owner: string): void {
    this.#unregisterCurrent();
    this.#generation += 1;
    this.#owner = owner;
    this.#syncedAt = null;
    this.#cappedIds.clear();
    this.#pushOnly = false;
    if (this.#firstSyncRetryTimer !== null) clearTimeout(this.#firstSyncRetryTimer);
    this.#firstSyncRetryTimer = null;
    this.#firstSyncRetries = 0;
  }

  #applyStoredSnapshot(owner: string, stored: BookmarksStored | null): void {
    this.#folders = stored?.folders ?? [];
    this.#bookmarks = stored?.bookmarks ?? [];
    this.#adoptPosition(stored);
    this.#rejected = [...this.#folders, ...this.#bookmarks].filter((r) => r.rejected).length;
    this.#capped = 0;
    if (owner === LOCAL_OWNER && !this.#folders.some((f) => f.isDefault)) {
      this.#folders = [seedDefault(this.#defaultIdFor(owner)), ...this.#folders];
    }
  }

  #load(owner: string): void {
    this.#resetOwnerState(owner);
    const last = readRaw("local", lastFolderKeyFor(owner));
    this.#lastFolder = last !== null && last.length > 0 ? last : null;
    const isLocal = owner === LOCAL_OWNER;
    this.#clock = isLocal ? null : createClock(deviceIdFor(owner), localClockStorage(owner));
    const raw = isLocal ? readJSON(LOCAL_KEY) : readJSON(cacheKeyFor(Number(owner)));
    this.#applyStoredSnapshot(owner, decodeBookmarksStored(raw));
    if (!isLocal) this.#writeCache();
  }

  #adoptPosition(stored: BookmarksStored | null): void {
    this.#since = stored?.since ?? 0;
    this.#after = stored?.after ?? -1;
    this.#base = stored?.base ?? 0;
    this.#sweep = stored?.sweep ?? false;
    this.#swept = stored?.swept ?? 0;
    this.#seen = stored?.seen ?? [];
    this.#epoch = stored?.epoch ?? null;
  }

  #sweptElsewhere(ownerId: number): boolean {
    const stored = decodeBookmarksStored(readJSON(cacheKeyFor(ownerId)));
    return stored !== null && stored.swept > this.#swept;
  }

  #mergeStored(): void {
    const ownerId = this.#accountId();
    if (ownerId === null) return;
    const stored = decodeBookmarksStored(readJSON(cacheKeyFor(ownerId)));
    if (stored === null) return;
    const swept = stored.swept > this.#swept;
    const restored = stored.epoch !== null && this.#epoch !== null && stored.epoch !== this.#epoch;
    if (swept) {
      const kept = new Set([...stored.folders, ...stored.bookmarks].map((row) => row.id));
      const survives = (row: { id: string; dirty: boolean; deleted: boolean }): boolean =>
        row.dirty || row.deleted || kept.has(row.id);
      this.#folders = this.#folders.filter((row) => survives(row));
      this.#bookmarks = this.#bookmarks.filter((row) => survives(row));
    }
    this.#folders = mergeRows(this.#folders, stored.folders, mergeFolderRow);
    this.#bookmarks = mergeRows(this.#bookmarks, stored.bookmarks, mergeBookmarkRow);
    if (restored) {
      this.#folders = this.#folders.map((row) => markDirty(row));
      this.#bookmarks = this.#bookmarks.map((row) => markDirty(row));
    }
    if (swept || restored) {
      this.#adoptPosition(stored);
      return;
    }
    this.#since = this.#since === 0 ? 0 : Math.max(this.#since, stored.since);
    this.#epoch = this.#epoch ?? stored.epoch;
  }

  #pruneIdleAccounts(): void {
    const prefix = "easyquran.bookmarks.user.";
    const now = Date.now();
    try {
      for (const key of Object.keys(localStorage).filter((k) => k.startsWith(prefix))) {
        const stored = decodeBookmarksStored(readJSON(key));
        if (stored === null || stored.lastSeenAt === 0) continue;
        if (key === cacheKeyFor(this.#accountId() ?? -1)) continue;
        if (now - stored.lastSeenAt < IDLE_ACCOUNT_MS) continue;
        tryWriteJSON(key, {
          ...stored,
          v: LOCAL_VERSION,
          folders: stored.folders.filter((f) => f.dirty),
          bookmarks: stored.bookmarks.filter((b) => b.dirty),
          since: 0,
          after: -1,
          base: 0,
          sweep: false,
          seen: [],
        });
      }
    } catch {}
  }

  #writeLocal(): void {
    this.#noteWrite(
      tryWriteJSON(LOCAL_KEY, {
        v: LOCAL_VERSION,
        folders: this.#folders,
        bookmarks: this.#bookmarks,
      }),
    );
  }

  #writeCache(): void {
    const ownerId = this.#accountId();
    if (ownerId === null) return;
    const stored: BookmarksStored & { readonly v: number } = {
      v: LOCAL_VERSION,
      folders: this.#folders,
      bookmarks: this.#bookmarks,
      since: this.#since,
      after: this.#after,
      base: this.#base,
      sweep: this.#sweep,
      swept: this.#swept,
      seen: this.#seen,
      epoch: this.#epoch,
      lastSeenAt: Date.now(),
    };
    this.#noteWrite(tryWriteJSON(cacheKeyFor(ownerId), stored));
  }

  #noteWrite(landed: boolean): void {
    if (landed === this.#storageFailed) {
      this.#storageFailed = !landed;
      this.#engine.setStorageDegraded?.(!landed);
    }
  }

  #absorb(local: BookmarksSnapshot): void {
    const localDefault = defaultFolderIdFor("local");
    const accountDefault = this.defaultFolderId;
    const remap = (id: string): string => (id === localDefault ? accountDefault : id);
    const at = (iso: string): string | null => {
      const ms = Date.parse(iso);
      return this.#clock?.stampAt(Number.isFinite(ms) ? ms : 0) ?? null;
    };
    const folders: BookmarkFolder[] = [];
    for (const folder of local.folders) {
      if (folder.isDefault) continue;
      const stamp = at(folder.updatedAt);
      const deletedStamp = folder.importedFrom === undefined ? folder.deletedStamp : stamp;
      folders.push({ ...folder, nameStamp: stamp, positionStamp: stamp, deletedStamp, dirty: true, acked: false });
    }
    const renamed = local.folders.find((f) => f.isDefault && f.name !== DEFAULT_FOLDER_NAME);
    if (renamed !== undefined) {
      folders.push({
        ...seedDefault(accountDefault),
        name: renamed.name,
        updatedAt: renamed.updatedAt,
        nameStamp: at(renamed.updatedAt),
        dirty: true,
      });
    }
    const marks = local.bookmarks.map((row) => ({
      ...row,
      folderId: remap(row.folderId),
      stamp: at(row.updatedAt),
      dirty: true,
      acked: false,
    }));
    this.#folders = mergeRows(this.#folders, folders, mergeFolderRow);
    this.#bookmarks = mergeRows(this.#bookmarks, marks, mergeBookmarkRow);
    this.#writeCache();
    if (!this.#storageFailed) removeJSON(LOCAL_KEY);
    const count = local.bookmarks.length;
    if (count > 0) for (const fn of this.#mergeListeners) fn(count);
  }

  async #drainQueued(ownerId: number, generation: number): Promise<void> {
    const domain = bookmarksDomainFor(ownerId);
    const queued = (await this.#engine.queued?.(domain)) ?? [];
    if (queued.length === 0 || generation !== this.#generation || this.#accountId() !== ownerId) return;
    this.#mergeStored();
    for (const { payload } of queued) this.#replayQueued(asObject(payload));
    this.#writeCache();
    if (!this.#storageFailed) await this.#engine.clear?.(domain);
  }

  #replayQueued(op: Record<string, unknown> | undefined): void {
    const id = asString(op?.id);
    const at = Date.parse(asString(op?.updatedAt) ?? "");
    if (op === undefined || id === undefined || !Number.isFinite(at)) return;
    const stamp = this.#clock?.stampAt(at) ?? null;
    const kind = asString(op.kind);
    if (kind === "bookmark.upsert") this.#replayBookmark(decodeBookmark(op), stamp);
    if (kind === "bookmark.delete") this.#replayBookmarkDelete(id, stamp);
    if (kind === "folder.upsert") this.#replayFolderUpsert(op, stamp);
    if (kind === "folder.delete") this.#replayFolderDelete(id, stamp);
  }

  #replayBookmarkDelete(id: string, stamp: string | null): void {
    const mark = this.#bookmarks.find((b) => b.id === id);
    if (mark !== undefined) this.#replayBookmark({ ...mark, deleted: true }, stamp);
  }

  #replayFolderUpsert(op: Record<string, unknown>, stamp: string | null): void {
    const row = decodeBookmarkFolder({ ...op, isDefault: op.id === this.defaultFolderId });
    if (row === null) return;
    const deletedStamp = this.#folders.find((f) => f.id === row.id)?.deletedStamp ?? null;
    this.#replayFolder({ ...row, nameStamp: stamp, positionStamp: stamp, deletedStamp }, stamp);
  }

  #replayFolderDelete(id: string, stamp: string | null): void {
    const folder = this.#folders.find((f) => f.id === id);
    if (folder !== undefined) this.#replayFolder({ ...folder, deleted: true, deletedStamp: stamp }, stamp);
  }

  #replayBookmark(row: Bookmark | null, stamp: string | null): void {
    if (row === null) return;
    const prev = this.#bookmarks.find((b) => b.id === row.id);
    if (prev !== undefined && compareStamps(prev.stamp, stamp) > 0) return;
    const acked = prev === undefined ? false : isAcked(prev);
    const next: Bookmark = { ...row, stamp, dirty: true, rejected: false, acked };
    this.#bookmarks = [...this.#bookmarks.filter((b) => b.id !== row.id), next];
  }

  #replayFolder(row: BookmarkFolder, stamp: string | null): void {
    const prev = this.#folders.find((f) => f.id === row.id);
    if (prev !== undefined && folderStamps(prev).some((seen) => compareStamps(seen, stamp) > 0)) return;
    const acked = prev === undefined ? false : isAcked(prev);
    const next: BookmarkFolder = { ...row, dirty: true, rejected: false, acked };
    this.#folders = [...this.#folders.filter((f) => f.id !== row.id), next];
  }

  #unregisterCurrent(): void {
    if (this.#registered === null) return;
    this.#unregister(this.#registered);
    this.#registered = null;
  }

  async #beginSync(ownerId: number): Promise<void> {
    const name = bookmarksDomainFor(ownerId);
    if (this.#registered === name) return;
    const generation = this.#generation;
    const isCurrent = (): boolean =>
      generation === this.#generation && this.#accountId() === ownerId && this.#registered === name;
    const domain = createBookmarksDomain(
      this.#auth,
      this.#state,
      ownerId,
      {
        dirtyRows: () => this.dirtyRows(),
        request: (sent) => this.request(sent),
        applyRound: (round, sent, request) => this.applyRound(round, sent, request),
        onUpgradeRequired: () => {
          this.#updateRequired = true;
        },
      },
      {
        isCurrent,
        onAccountMismatch: () => {
          if (!isCurrent()) return;
          this.suspendAuth();
          this.#state.notifySessionLost?.();
        },
      },
    );
    const roundOf = domain.round?.bind(domain);
    let drained: Promise<void> | null = null;
    const adapter: RegisteredSyncDomain = {
      ...domain,
      round: async (signal, options) => {
        if (roundOf === undefined) return { more: false };
        if (this.#engine.queued !== undefined) {
          drained ??= this.#drainQueued(ownerId, generation).catch(() => undefined);
          await drained;
        }
        try {
          return await roundOf(signal, options);
        } catch (err) {
          if (err instanceof SyncSnapshotTooLargeError && isCurrent()) this.#pushOnly = true;
          if (err instanceof SyncPausedError) this.#scheduleFirstSyncRetry(ownerId, generation);
          throw err;
        }
      },
    };
    this.#register(adapter);
    this.#registered = name;
    this.#engine.start();
    await this.#engine.flush(name).catch(() => undefined);
  }

  #scheduleFirstSyncRetry(ownerId: number, generation: number): void {
    if (this.#firstSyncRetryTimer !== null || this.#syncedAt !== null) return;
    if (this.#firstSyncRetries >= FIRST_SYNC_RETRY_MAX) return;
    this.#firstSyncRetries += 1;
    this.#firstSyncRetryTimer = setTimeout(() => {
      this.#firstSyncRetryTimer = null;
      if (generation !== this.#generation || this.#accountId() !== ownerId) return;
      void this.#engine.flush(bookmarksDomainFor(ownerId)).catch(() => undefined);
    }, FIRST_SYNC_RETRY_MS);
  }
}

export function createBookmarksStore(deps: BookmarksStoreDeps): BookmarksStore {
  return new BookmarksStore(deps);
}

export const bookmarks: BookmarksStore = createBookmarksStore({
  engine: syncEngine,
  auth: authClient,
});
