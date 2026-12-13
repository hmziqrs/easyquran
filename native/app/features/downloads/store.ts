import { computed, signal } from "nsh";
import { EqQuran } from "eq-native";
import { PlatformStore, QuranStore, tr } from "../../stores/app";
import { asList, asRecord, catalogue, describeError, num, scriptLabel, str, trArgs } from "../reader/data";

export interface Progress {
  loaded: number;
  total: number;
}

export interface DownloadItem {
  id: string;
  kind: "arabic" | "translation" | "tafsir";
  name: string;
  detail: string;
  sizeBytes: number;
  bundled: boolean;
}

export interface Usage {
  totalBytes: number;
  partialBytes: number;
  byId: ReadonlyMap<string, number>;
}

const progress = signal<ReadonlyMap<string, Progress>>(new Map());
const failed = signal<ReadonlySet<string>>(new Set());
const usageState = signal<Usage>({ totalBytes: 0, partialBytes: 0, byId: new Map() });
const notice = signal<string | null>(null);

export const DownloadsStore = {
  progress: (): ReadonlyMap<string, Progress> => progress(),
  failed: (): ReadonlySet<string> => failed(),
  usage: (): Usage => usageState(),
  notice: (): string | null => notice(),
  dismissNotice: (): void => notice.set(null),
};

export const running = computed(() => progress().size);

function sizeOfProfile(id: string): number {
  for (const item of asList(EqQuran.sourceProfiles())) {
    const record = asRecord(item);
    if (str(record, "source") === id) return num(record, "sizeBytes");
  }
  return 0;
}

export function arabicItems(): DownloadItem[] {
  const bundled = new Set(EqQuran.bundledIds());
  return EqQuran.enabledScripts().map((id) => ({
    id,
    kind: "arabic" as const,
    name: scriptLabel(id),
    detail: tr("downloads_quran_heading", "Qur'an text"),
    sizeBytes: sizeOfProfile(id),
    bundled: bundled.has(id),
  }));
}

export function translationItems(): DownloadItem[] {
  return catalogue().map((entry) => ({
    id: entry.id,
    kind: entry.isTafsir ? ("tafsir" as const) : ("translation" as const),
    name: entry.name,
    detail: [entry.flag, entry.nativeName || entry.language, entry.translator].filter((part) => part !== "").join(" · "),
    sizeBytes: entry.sizeBytes,
    bundled: entry.bundled,
  }));
}

export async function refreshUsage(): Promise<void> {
  try {
    const record = asRecord(await EqQuran.usage());
    const byId = new Map<string, number>();
    for (const item of asList(record?.artifacts)) {
      const artifact = asRecord(item);
      byId.set(str(artifact, "id"), num(artifact, "bytes"));
    }
    usageState.set({ totalBytes: num(record, "totalBytes"), partialBytes: num(record, "partialBytes"), byId });
  } catch (error) {
    PlatformStore.report(error);
  }
}

export async function refresh(): Promise<void> {
  await QuranStore.reloadInstalled();
  await refreshUsage();
}

function withProgress(id: string, value: Progress | null): void {
  const next = new Map(progress());
  if (value === null) next.delete(id);
  else next.set(id, value);
  progress.set(next);
}

function markFailed(id: string, on: boolean): void {
  const next = new Set(failed());
  if (on) next.add(id);
  else next.delete(id);
  failed.set(next);
}

export async function download(item: DownloadItem): Promise<void> {
  if (progress().has(item.id)) return;
  markFailed(item.id, false);
  withProgress(item.id, { loaded: 0, total: item.sizeBytes });
  try {
    await EqQuran.download(item.id, (update) => withProgress(item.id, { loaded: update.loaded, total: update.total }));
    withProgress(item.id, null);
    await refresh();
  } catch (error) {
    withProgress(item.id, null);
    markFailed(item.id, true);
    PlatformStore.breadcrumb(`download ${item.id} failed: ${describeError(error)}`);
    notice.set(trArgs("native_downloads_failed", "{name} couldn't download.", { name: item.name }));
  }
}

export async function remove(item: DownloadItem): Promise<void> {
  try {
    await EqQuran.delete(item.id);
    await refresh();
  } catch (error) {
    PlatformStore.report(error);
    notice.set(describeError(error));
  }
}

export async function prune(): Promise<void> {
  const pinned = [...EqQuran.bundledIds(), EqQuran.defaultSource(), QuranStore.bundled()];
  try {
    const evicted = await EqQuran.prune(pinned);
    await refresh();
    notice.set(trArgs("native_downloads_pruned", "Removed {count} unused downloads.", { count: evicted.length }));
  } catch (error) {
    PlatformStore.report(error);
    notice.set(describeError(error));
  }
}
