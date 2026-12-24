import { effect, signal } from "nsh";
import { AlertDialog } from "nsh/base";
import { EqI18n, EqQuran, EqRoutes } from "eq-native";

import { I18nStore, PlatformStore, SyncStore, tr } from "../../stores/app";
import { pushUndo, undoEpoch } from "../../stores/undo";
import { toast } from "../../ui";

export type Args = Record<string, string | number>;

export interface Folder {
  id: string;
  name: string;
  isDefault: boolean;
  position: number;
}

export interface Bookmark {
  id: string;
  folderId: string;
  surah: number;
  ayah: number;
  sourceId: string | null;
  createdAt: number;
  dirty: boolean;
  rejected: boolean;
}

export interface Library {
  defaultFolderId: string | null;
  folders: Folder[];
  bookmarks: Bookmark[];
}

export interface Thread {
  id: string;
  scope: string;
  surah: number;
  ayah: number;
  sourceId: string | null;
  device: string;
  deviceName: string | null;
  updatedAt: number;
  endReason: string | null;
  state: string;
}

export interface ReadingMark {
  surah: number;
  ayah: number;
  sourceId: string | null;
  setAt: number;
}

export interface SyncStatus {
  phase: string;
  pending: number;
  rejected: number;
  capped: number;
  lastSyncAt: number;
  lastError: string | null;
  sessionLost: boolean;
  signedIn: boolean;
}

export const EMPTY_LIBRARY: Library = { defaultFolderId: null, folders: [], bookmarks: [] };

type Row = Record<string, unknown>;

function record(value: unknown): Row {
  if (typeof value === "object" && value !== null && !Array.isArray(value)) return value as Row;
  return {};
}

function list(value: unknown): unknown[] {
  if (Array.isArray(value)) return value;
  return [];
}

function str(row: Row, key: string): string {
  const value = row[key];
  if (typeof value === "string") return value;
  if (typeof value === "number") return String(value);
  return "";
}

function optStr(row: Row, key: string): string | null {
  const value = row[key];
  if (typeof value === "string") return value;
  return null;
}

function num(row: Row, key: string): number {
  const value = row[key];
  if (typeof value === "number") return value;
  if (typeof value === "string") {
    const parsed = Number(value);
    if (Number.isFinite(parsed)) return parsed;
  }
  return 0;
}

function time(row: Row, key: string): number {
  const value = row[key];
  if (typeof value === "number") return value;
  if (typeof value === "string") {
    const parsed = Date.parse(value);
    if (Number.isFinite(parsed)) return parsed;
  }
  return 0;
}

function flag(row: Row, key: string): boolean {
  return row[key] === true;
}

export function parseFolder(value: unknown): Folder {
  const row = record(value);
  return { id: str(row, "id"), name: str(row, "name"), isDefault: flag(row, "isDefault"), position: num(row, "position") };
}

function parseBookmark(value: unknown): Bookmark {
  const row = record(value);
  return {
    id: str(row, "id"),
    folderId: str(row, "folderId"),
    surah: num(row, "surah"),
    ayah: num(row, "ayah"),
    sourceId: optStr(row, "sourceId"),
    createdAt: time(row, "createdAt"),
    dirty: flag(row, "dirty"),
    rejected: flag(row, "rejected"),
  };
}

export function parseLibrary(value: unknown): Library {
  const row = record(value);
  const folders = list(row.folders).map(parseFolder);
  folders.sort((a, b) => a.position - b.position || a.name.localeCompare(b.name));
  const bookmarks = list(row.bookmarks).map(parseBookmark);
  bookmarks.sort((a, b) => b.createdAt - a.createdAt);
  return { defaultFolderId: optStr(row, "defaultFolderId"), folders, bookmarks };
}

export function parseThread(value: unknown): Thread | null {
  const row = record(value);
  const id = str(row, "id");
  if (id === "") return null;
  return {
    id,
    scope: str(row, "scope"),
    surah: num(row, "surah"),
    ayah: num(row, "ayah"),
    sourceId: optStr(row, "sourceId"),
    device: str(row, "device"),
    deviceName: optStr(row, "deviceName"),
    updatedAt: time(row, "updatedAt"),
    endReason: optStr(row, "endReason"),
    state: str(row, "state"),
  };
}

export function parseThreads(value: unknown): Thread[] {
  const out: Thread[] = [];
  for (const entry of list(value)) {
    const thread = parseThread(entry);
    if (thread !== null) out.push(thread);
  }
  out.sort((a, b) => b.updatedAt - a.updatedAt);
  return out;
}

export function parseReadingMark(value: unknown): ReadingMark | null {
  if (value === null || value === undefined) return null;
  const row = record(value);
  const surah = num(row, "surah");
  if (surah < 1) return null;
  return { surah, ayah: num(row, "ayah"), sourceId: optStr(row, "sourceId"), setAt: time(row, "setAt") };
}

export function parseStatus(value: unknown): SyncStatus {
  const row = record(value);
  return {
    phase: str(row, "phase"),
    pending: num(row, "pending"),
    rejected: num(row, "rejected"),
    capped: num(row, "capped"),
    lastSyncAt: time(row, "lastSyncAt"),
    lastError: optStr(row, "lastError"),
    sessionLost: flag(row, "sessionLost"),
    signedIn: flag(row, "signedIn"),
  };
}

function fill(text: string, args: Args): string {
  return text.replace(/\{(\w+)\}/g, (whole: string, name: string) => {
    const value = args[name];
    if (value === undefined) return whole;
    return String(value);
  });
}

export function trf(key: string, fallback: string, args: Args): string {
  if (!EqI18n.has(key)) return fill(fallback, args);
  return EqI18n.tArgs(I18nStore.locale(), key, args);
}

export function surahName(surah: number): string {
  const name = str(record(EqQuran.surah(surah)), "name");
  if (name === "") return String(surah);
  return name;
}

export function surahAyahCount(surah: number): number {
  return num(record(EqQuran.surah(surah)), "ayahCount");
}

export function reference(surah: number, ayah: number): string {
  return `${surahName(surah)} ${surah}:${ayah}`;
}

export function versePath(surah: number, ayah: number, sourceId: string | null): string {
  return EqRoutes.surahAyahPath(surah, ayah, sourceId) ?? EqRoutes.surahAyahPath(surah, ayah) ?? `/${surah}`;
}

export function shortDate(ms: number): string {
  if (ms <= 0) return "";
  try {
    return new Date(ms).toLocaleDateString(I18nStore.locale(), { year: "numeric", month: "short", day: "numeric" });
  } catch {
    return new Date(ms).toISOString().slice(0, 10);
  }
}

const version = signal(0);

export function libraryVersion(): number {
  return version() + SyncStore.version();
}

export function bumpLibrary(): void {
  version.update((n) => n + 1);
}

export interface Loaded<T> {
  value: () => T;
  loading: () => boolean;
}

export function loader<T>(read: () => Promise<T>, initial: T): Loaded<T> {
  const value = signal<T>(initial);
  const loading = signal(true);
  let seq = 0;
  effect(() => {
    libraryVersion();
    if (!SyncStore.ready()) return;
    seq += 1;
    const mine = seq;
    read().then(
      (next) => {
        if (mine !== seq) return;
        value.set(next);
        loading.set(false);
      },
      (error: unknown) => {
        PlatformStore.report(error);
        if (mine === seq) loading.set(false);
      },
    );
  });
  return { value: () => value(), loading: () => loading() };
}

export function saveFailed(error: unknown): void {
  PlatformStore.report(error);
  toast.error(tr("reader_bookmarks_save_error", "Couldn't save your last change — please try again."));
}

export async function attempt(run: () => Promise<unknown>): Promise<boolean> {
  try {
    await run();
    return true;
  } catch (error) {
    saveFailed(error);
    return false;
  } finally {
    bumpLibrary();
  }
}

export function offerUndo(message: string, revert: () => Promise<unknown>): void {
  let spent = false;
  const epoch = undoEpoch();
  const run = async (): Promise<void> => {
    if (spent || epoch !== undoEpoch()) return;
    spent = true;
    await attempt(revert);
  };
  pushUndo({ label: message, undo: run });
  toast(message, {
    action: {
      label: tr("reader_bookmarks_undo", "Undo"),
      onPress: () => {
        void run();
      },
    },
  });
}

export async function confirmAction(title: string, description: string | null, confirm: string): Promise<boolean> {
  const result = await AlertDialog.show({
    title,
    description,
    actions: [
      { id: "cancel", label: tr("reader_bookmarks_cancel", "Cancel"), role: "cancel" },
      { id: "confirm", label: confirm, role: "destructive" },
    ],
  });
  return result.action === "confirm";
}

export async function promptName(title: string, initial: string, save: string): Promise<string | null> {
  const result = await AlertDialog.show({
    title,
    actions: [
      { id: "cancel", label: tr("reader_bookmarks_cancel", "Cancel"), role: "cancel" },
      { id: "save", label: save, role: "default" },
    ],
    input: {
      defaultValue: initial,
      placeholder: tr("reader_bookmarks_new_folder_placeholder", "Folder name"),
      selectTextOnFocus: true,
      required: true,
    },
  });
  if (result.action !== "save") return null;
  const name = (result.value ?? "").trim();
  if (name === "") return null;
  return name;
}
