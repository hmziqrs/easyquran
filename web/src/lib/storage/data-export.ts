import { delay, sortBy, uniqBy } from "es-toolkit";
import { toast } from "svelte-sonner";

import { authClient, type AuthClient } from "#lib/auth/auth-client.js";
import { authState } from "#lib/auth/auth-state.svelte.js";
import {
  decodeBookmark,
  decodeBookmarkFolder,
  verseKeyOf,
  type Bookmark,
  type BookmarkFolder,
} from "#lib/bookmarks/schema.js";
import { bookmarks, type BookmarkImportCounts, type CachedBookmarks } from "#lib/bookmarks/store.svelte.js";
import type { VerseKey } from "#lib/data/quran.js";
import {
  decodeCards,
  homeCards,
  SCHEMA_VERSION as CARDS_SCHEMA_VERSION,
  type HomeCard,
} from "#lib/home/cards.svelte.js";
import {
  reader_export_account_cached,
  reader_export_account_unconfirmed,
  reader_export_history_incomplete,
  reader_export_history_preparing,
} from "#lib/i18n/m/reader.js";
import {
  decodeArchivePage,
  decodeProgressRow,
  decodeThread,
  type ReadingThread,
  type SurahProgress,
} from "#lib/sessions/schema.js";
import { sessions, type CachedHistory } from "#lib/sessions/store.svelte.js";
import {
  decodeSettingsDoc,
  toSettingsDoc,
  applySettingsDoc,
  type SettingsDoc,
} from "#lib/settings/settings-document.js";
import { fittingCount, holdingRoomFor } from "#lib/storage/data-export-room.js";
import { asArray, asNumber, asObject, asString } from "#lib/storage/decoders.js";
import { reader } from "#lib/stores/reader.svelte.js";

export const EXPORT_FORMAT = "easyquran.export";
export const EXPORT_VERSION = 1;
const NOTE_TEXT_MAX = 20_000;
const ARCHIVE_PAGE = 50;
const ARCHIVE_PAGES_MAX = 1_000;
const THROTTLE_WAITS_MAX = 10;
const THROTTLE_WAIT_MAX_S = 60;
const THROTTLE_WAIT_DEFAULT_S = 5;
const INCOMPLETE_TOAST_MS = 15_000;

export interface ExportNote {
  readonly surah: number;
  readonly ayah: number;
  readonly text: string;
  readonly sourceId: string | null;
  readonly updatedAt: number | null;
}

export type ExportThread = Omit<
  ReadingThread,
  | "identityStamp"
  | "cursorStamp"
  | "lifecycleStamp"
  | "deviceId"
  | "deviceName"
  | "dirty"
  | "rejected"
  | "acked"
  | "restamped"
  | "extras"
>;
export type ExportProgress = Omit<SurahProgress, "dirty"> & { readonly surah: number };
export type ExportFolder = Omit<
  BookmarkFolder,
  "nameStamp" | "positionStamp" | "deletedStamp" | "deleted" | "dirty" | "rejected"
>;
export type ExportBookmark = Omit<Bookmark, "stamp" | "deleted" | "dirty" | "rejected">;

export interface ExportBundle {
  readonly format: typeof EXPORT_FORMAT;
  readonly version: number;
  readonly exportedAt: string;
  readonly settings: SettingsDoc;
  readonly folders: readonly ExportFolder[];
  readonly bookmarks: readonly ExportBookmark[];
  readonly threads: readonly ExportThread[];
  readonly progress: readonly ExportProgress[];
  readonly notes: readonly ExportNote[];
  readonly cards: readonly HomeCard[];
  readonly accountData?: "device-cache";
}

export interface ExportSources {
  readonly settings: SettingsDoc;
  readonly folders: readonly BookmarkFolder[];
  readonly bookmarks: readonly Bookmark[];
  readonly threads: readonly ReadingThread[];
  readonly progress?: readonly ExportProgress[];
  readonly notes: readonly ExportNote[];
  readonly cards: readonly HomeCard[];
  readonly accountData?: "device-cache";
}

export function buildExportBundle(sources: ExportSources, now: Date): ExportBundle {
  return {
    format: EXPORT_FORMAT,
    version: EXPORT_VERSION,
    exportedAt: now.toISOString(),
    settings: sources.settings,
    folders: sources.folders
      .filter((f) => !f.deleted)
      .map((f) => ({
        id: f.id,
        name: f.name,
        isDefault: f.isDefault,
        position: f.position,
        createdAt: f.createdAt,
        updatedAt: f.updatedAt,
      })),
    bookmarks: sources.bookmarks
      .filter((b) => !b.deleted)
      .map((b) => ({
        id: b.id,
        folderId: b.folderId,
        surah: b.surah,
        ayah: b.ayah,
        endSurah: b.endSurah,
        endAyah: b.endAyah,
        sourceId: b.sourceId,
        createdAt: b.createdAt,
        updatedAt: b.updatedAt,
      })),
    threads: sources.threads
      .filter((t) => t.state !== "deleted")
      .map((t) => ({
        id: t.id,
        origin: t.origin,
        originRef: t.originRef,
        scope: t.scope,
        boundEnd: t.boundEnd,
        surah: t.surah,
        ayah: t.ayah,
        localPage: t.localPage,
        ratio: t.ratio,
        sourceId: t.sourceId,
        device: t.device,
        startedAt: t.startedAt,
        updatedAt: t.updatedAt,
        endedAt: t.endedAt,
        endReason: t.endReason,
        state: t.state,
      })),
    progress: (sources.progress ?? []).map((p) => ({
      surah: p.surah,
      furthestAyah: p.furthestAyah,
      updatedAt: p.updatedAt,
    })),
    notes: [...sources.notes],
    cards: [...sources.cards],
    ...(sources.accountData !== undefined && { accountData: sources.accountData }),
  };
}

export type ParseFailure = "not-export" | "malformed" | "future-version";

export interface ParsedImport {
  readonly settings: SettingsDoc;
  readonly folders: readonly BookmarkFolder[];
  readonly bookmarks: readonly Bookmark[];
  readonly threads: readonly ReadingThread[];
  readonly progress: readonly ExportProgress[];
  readonly notes: readonly ExportNote[];
  readonly cards: readonly HomeCard[];
  readonly invalid: number;
}

export type ParseOutcome =
  | { readonly ok: true; readonly value: ParsedImport }
  | { readonly ok: false; readonly reason: ParseFailure };

function decodeNote(raw: unknown): ExportNote | undefined {
  const obj = asObject(raw);
  const surah = asNumber(obj?.surah, 1, 114);
  const ayah = asNumber(obj?.ayah, 1, 286);
  const text = asString(obj?.text);
  if (obj === undefined || surah === undefined || ayah === undefined) return undefined;
  if (text === undefined || text.length === 0 || text.length > NOTE_TEXT_MAX) return undefined;
  const sourceId = asString(obj.sourceId);
  return {
    surah,
    ayah,
    text,
    sourceId: sourceId !== undefined && sourceId.length > 0 ? sourceId : null,
    updatedAt: asNumber(obj.updatedAt, 0, Number.MAX_SAFE_INTEGER) ?? null,
  };
}

function lengthOf(raw: unknown): number {
  return Array.isArray(raw) ? raw.length : 0;
}

export function parseExportBundle(raw: unknown): ParseOutcome {
  const obj = asObject(raw);
  if (obj === undefined) return { ok: false, reason: "malformed" };
  if (obj.format !== EXPORT_FORMAT) return { ok: false, reason: "not-export" };
  const version = asNumber(obj.version, 1, Number.MAX_SAFE_INTEGER);
  if (version === undefined || !Number.isInteger(version)) return { ok: false, reason: "malformed" };
  if (version > EXPORT_VERSION) return { ok: false, reason: "future-version" };
  const settings = decodeSettingsDoc(obj.settings);
  const lists = [obj.folders, obj.bookmarks, obj.threads, obj.notes, obj.cards];
  if (settings === null || !lists.every((list) => Array.isArray(list))) {
    return { ok: false, reason: "malformed" };
  }
  const folders = asArray(obj.folders, (row) => decodeBookmarkFolder(row) ?? undefined);
  const items = asArray(obj.bookmarks, (row) => decodeBookmark(row) ?? undefined);
  const threads = asArray(obj.threads, (row) => {
    const thread = decodeThread(row);
    return thread === null || thread.state === "deleted" ? undefined : thread;
  });
  const progress = asArray(obj.progress, decodeProgressRow);
  const notes = asArray(obj.notes, decodeNote);
  const cards = decodeCards({ v: CARDS_SCHEMA_VERSION, cards: obj.cards });
  const invalid =
    lengthOf(obj.folders) -
    folders.length +
    (lengthOf(obj.bookmarks) - items.length) +
    (lengthOf(obj.threads) - threads.length) +
    (lengthOf(obj.progress) - progress.length) +
    (lengthOf(obj.notes) - notes.length) +
    (lengthOf(obj.cards) - cards.length);
  return {
    ok: true,
    value: { settings, folders, bookmarks: items, threads, progress, notes, cards, invalid },
  };
}

export interface ImportPorts {
  readonly bookmarks: {
    importRows(folders: readonly BookmarkFolder[], items: readonly Bookmark[]): BookmarkImportCounts;
  };
  readonly sessions: {
    readonly all: readonly ReadingThread[];
    importThreads(threads: readonly ReadingThread[]): number;
    importProgress(rows: readonly ExportProgress[]): void;
  };
  readonly cards: {
    readonly list: readonly HomeCard[];
    add(card: HomeCard): boolean;
  };
  readonly notes: {
    getNote(key: VerseKey): string;
    setNote(key: VerseKey, text: string, sourceId: string | null): void;
  };
  readonly applySettings: (doc: SettingsDoc) => void;
}

export interface ImportSummary {
  readonly added: number;
  readonly skipped: number;
  readonly notKept: number;
  readonly invalid: number;
}

interface Tally {
  readonly added: number;
  readonly notKept: number;
}

function importThreadRows(port: ImportPorts["sessions"], threads: readonly ReadingThread[]): Tally {
  const before = new Set(port.all.map((thread) => thread.id));
  const fresh = uniqBy(
    threads.filter((thread) => !before.has(thread.id)),
    (thread) => thread.id,
  );
  port.importThreads(fresh);
  const after = new Set(port.all.map((thread) => thread.id));
  const added = fresh.filter((thread) => after.has(thread.id)).length;
  return { added, notKept: fresh.length - added };
}

function pickNotes(port: ImportPorts["notes"], notes: readonly ExportNote[]) {
  const unwritten = notes.filter((note) => port.getNote(verseKeyOf(note.surah, note.ayah)) === "");
  const fresh = uniqBy(unwritten, (note) => verseKeyOf(note.surah, note.ayah));
  const fitting = fresh.slice(0, fittingCount(fresh));
  return { fitting, notKept: fresh.length - fitting.length };
}

function importCards(port: ImportPorts["cards"], cards: readonly HomeCard[]): Tally {
  const known = new Set(port.list.map((card) => card.id));
  const fresh = uniqBy(
    cards.filter((card) => !known.has(card.id)),
    (card) => card.id,
  );
  const added = fresh.filter((card) => port.add(card)).length;
  return { added, notKept: fresh.length - added };
}

export function applyImport(parsed: ParsedImport, ports: ImportPorts): ImportSummary {
  ports.applySettings(parsed.settings);
  const fromBookmarks = ports.bookmarks.importRows(parsed.folders, parsed.bookmarks);
  const notes = pickNotes(ports.notes, parsed.notes);
  const cards = importCards(ports.cards, parsed.cards);
  ports.sessions.importProgress(parsed.progress);
  // why: note writes are debounced, so the history import must not take the room they are about to use.
  const threads = holdingRoomFor(notes.fitting, () => importThreadRows(ports.sessions, parsed.threads));
  for (const note of notes.fitting) {
    ports.notes.setNote(verseKeyOf(note.surah, note.ayah), note.text, note.sourceId);
  }
  const offered =
    parsed.folders.length + parsed.bookmarks.length + parsed.threads.length + parsed.notes.length + parsed.cards.length;
  const added = fromBookmarks.folders + fromBookmarks.bookmarks + threads.added + notes.fitting.length + cards.added;
  const notKept = fromBookmarks.notKept + threads.notKept + notes.notKept + cards.notKept;
  return { added, skipped: offered - added - notKept, notKept, invalid: parsed.invalid };
}

function hydrateLocalStores(): void {
  homeCards.hydrate();
  reader.hydrate();
}

export function livePorts(): ImportPorts {
  hydrateLocalStores();
  sessions.syncOwner();
  return {
    bookmarks,
    sessions,
    cards: homeCards,
    notes: reader,
    applySettings: (doc) => applySettingsDoc(doc),
  };
}

export function collectExportSources(): ExportSources {
  hydrateLocalStores();
  sessions.syncOwner();
  reader.syncNotes();
  return {
    settings: toSettingsDoc(),
    folders: [...bookmarks.folders],
    bookmarks: [...bookmarks.bookmarks],
    threads: [...sessions.all],
    progress: sessions.progressRows,
    notes: reader.noteEntries.map((entry) => ({
      surah: entry.surah,
      ayah: entry.ayah,
      text: entry.text,
      sourceId: entry.sourceId,
      updatedAt: entry.updatedAt,
    })),
    cards: [...homeCards.list],
  };
}

type ExportGap = "none" | "history" | "account" | "cached";

interface ServerHistory {
  readonly threads: readonly ReadingThread[];
  readonly gap: ExportGap;
}

const GAP_MESSAGES = {
  history: reader_export_history_incomplete,
  account: reader_export_account_unconfirmed,
  cached: reader_export_account_cached,
} satisfies Record<Exclude<ExportGap, "none">, unknown>;

async function requestArchive(client: Pick<AuthClient, "get">, before: string | null) {
  const query = new URLSearchParams({ limit: String(ARCHIVE_PAGE) });
  if (before !== null) query.set("before", before);
  try {
    return await client.get<unknown>(`/reading-session/v1/archive?${query}`);
  } catch {
    return null;
  }
}

async function fetchServerHistory(client: Pick<AuthClient, "get">): Promise<ServerHistory> {
  const threads: ReadingThread[] = [];
  let before: string | null = null;
  let waits = 0;
  let pages = 0;
  while (pages < ARCHIVE_PAGES_MAX) {
    const res = await requestArchive(client, before);
    if (res?.status === 429 && waits < THROTTLE_WAITS_MAX) {
      waits += 1;
      await delay(Math.min(res.retryAfter ?? THROTTLE_WAIT_DEFAULT_S, THROTTLE_WAIT_MAX_S) * 1_000);
      continue;
    }
    const page = res?.ok ? decodeArchivePage(res.data) : null;
    if (page === null) break;
    threads.push(...page.sessions);
    if (page.next === null) return { threads, gap: "none" };
    if (page.next === before) break;
    before = page.next;
    pages += 1;
  }
  return { threads, gap: "history" };
}

function signedInId(): number | null {
  const user = authState.authenticated ? authState.user : null;
  if (user === null) return null;
  const otherTab = authState.sessionHint?.userId ?? user.id;
  return otherTab === user.id ? user.id : null;
}

async function accountHistory(): Promise<ServerHistory> {
  if (authState.unknown && authState.sessionHint !== null) await authState.probe();
  const owner = signedInId();
  if (owner === null) return { threads: [], gap: authState.sessionHint === null ? "none" : "account" };
  const preparing = toast.loading(reader_export_history_preparing());
  const history = await fetchServerHistory(authClient);
  toast.dismiss(preparing);
  return signedInId() === owner ? history : { threads: [], gap: "history" };
}

function withServerHistory(sources: ExportSources, history: ServerHistory): ExportSources {
  return { ...sources, threads: uniqBy([...sources.threads, ...history.threads], (thread) => thread.id) };
}

interface CachedAccount {
  readonly marks: CachedBookmarks;
  readonly history: CachedHistory;
}

function unconfirmedAccount(): CachedAccount | null {
  const owner = authState.unknown ? (authState.sessionHint?.userId ?? null) : null;
  if (owner === null) return null;
  const marks = bookmarks.cachedFor(owner);
  const history = sessions.cachedFor(owner);
  if (marks === null && history === null) return null;
  return { marks: marks ?? { folders: [], bookmarks: [] }, history: history ?? { threads: [], progress: [] } };
}

function withCachedAccount(sources: ExportSources, { marks, history }: CachedAccount): ExportSources {
  const hasDefault = marks.folders.some((folder) => folder.isDefault);
  const guestFolders = sources.folders.filter((folder) => !hasDefault || !folder.isDefault);
  const progress = sortBy([...history.progress, ...(sources.progress ?? [])], [(row) => -row.furthestAyah]);
  return {
    ...sources,
    folders: uniqBy([...marks.folders, ...guestFolders], (folder) => folder.id),
    bookmarks: uniqBy([...marks.bookmarks, ...sources.bookmarks], (bookmark) => bookmark.id),
    threads: uniqBy([...history.threads, ...sources.threads], (thread) => thread.id),
    progress: uniqBy(progress, (row) => row.surah),
    accountData: "device-cache",
  };
}

function saveBundle(bundle: ExportBundle, now: Date): void {
  const blob = new Blob([JSON.stringify(bundle)], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = `easyquran-export-${now.toISOString().slice(0, 10)}.json`;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1_000);
}

async function runExport(now: Date): Promise<void> {
  const history = await accountHistory().catch((): ServerHistory => ({ threads: [], gap: "history" }));
  const shown = collectExportSources();
  const cached = unconfirmedAccount();
  const sources = cached === null ? shown : withCachedAccount(shown, cached);
  const gap = cached === null ? history.gap : "cached";
  saveBundle(buildExportBundle(withServerHistory(sources, history), now), now);
  if (gap !== "none") toast.error(GAP_MESSAGES[gap](), { duration: INCOMPLETE_TOAST_MS });
}

let exporting: Promise<void> | null = null;

export function downloadExportFile(now: Date = new Date()): Promise<void> {
  exporting ??= runExport(now).finally(() => {
    exporting = null;
  });
  return exporting;
}
