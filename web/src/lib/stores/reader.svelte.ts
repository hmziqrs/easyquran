import type { ArabicFontId, TranslationFamily } from "#lib/config/reader-fonts.js";
import type { ReaderPositionState } from "#lib/data/mushaf-divisions.js";
import type { QuranSourceId } from "#lib/data/quran-types.js";
import type { VerseKey } from "#lib/data/quran.js";

import { createAnnotations, type NoteEntry, type NoteSnapshot } from "./annotations.svelte";
import {
  type BrowseMode,
  type LastReadAnchor,
  type NoteMeta,
  type ReaderMode,
  createReaderCore,
} from "./reader-core.svelte";
import { createReaderPersistence } from "./reader-persistence.svelte";
import { createReaderSession } from "./reader-session.svelte";
import { createReaderSettings } from "./reader-settings.svelte";
import { createReaderShare, type ShareOptions, type ShareResult, type ShareVerse } from "./reader-share.svelte";
import { createVerseCache } from "./verse-cache.svelte";

export { BrowseMode } from "./reader-core.svelte";
export type { ReaderMode } from "./reader-core.svelte";

export interface ReaderApi {
  hydrate(modeOverride?: ReaderMode): void;
  dispose(): void;
  readonly browseMode: BrowseMode;
  readonly browseSurah: boolean;
  readonly browseAyah: boolean;
  readonly browseJuz: boolean;
  readonly browsePage: boolean;
  setBrowse(browse: BrowseMode): void;
  readonly current: number;
  readonly openNote: VerseKey | null;
  toggleNote(key: VerseKey): void;
  setCurrent(num: number): void;
  openVerse(num: number): void;
  markRead(num: number, n: number, sourceId?: string): void;
  readonly arabicSizePx: string;
  bigger(): void;
  smaller(): void;
  readonly arabicFont: ArabicFontId;
  setArabicFont(id: ArabicFontId): void;
  readonly arabicScript: QuranSourceId;
  setArabicScript(id: QuranSourceId): void;
  readonly translationSizePx: string;
  growTranslation(): void;
  shrinkTranslation(): void;
  readonly translationFamily: TranslationFamily;
  setTranslationFamily(family: TranslationFamily): void;
  readonly mode: ReaderMode;
  readonly isVerseMode: boolean;
  readonly isReadingMode: boolean;
  setMode(mode: ReaderMode): void;
  readonly position: ReaderPositionState | null;
  setPosition(position: ReaderPositionState | null): void;
  getNote(key: VerseKey): string;
  setNote(key: VerseKey, v: string, sourceId?: string | null): void;
  getNoteMeta(key: VerseKey): NoteMeta | null;
  readonly noteEntries: readonly NoteEntry[];
  removeNote(key: VerseKey): NoteSnapshot | null;
  restoreNote(key: VerseKey, snapshot: NoteSnapshot): void;
  syncNotes(): void;
  readonly lastRead: { num: number; n: number; sourceId?: string } | null;
  readonly hasLastRead: boolean;
  readonly lastReadRef: string;
  readonly lastReadAnchor: LastReadAnchor | null;
  setLastReadAnchor(anchor: LastReadAnchor): void;
  readonly pendingAnchor: LastReadAnchor | null;
  setPendingAnchor(anchor: LastReadAnchor | null): void;
  consumePendingAnchor(): LastReadAnchor | null;
  progressFor(num: number): number | null;
  versesFor(num: number): string[];
  seedAyahs(ayahs: readonly { key: VerseKey; text: string }[]): void;
  refreshFromWorker(num: number): Promise<void>;
  copyVerse(key: VerseKey, text: string): Promise<boolean>;
  shareVerse(key: VerseKey, text: string): Promise<ShareResult>;
  shareRange(from: VerseKey, to: VerseKey, verses: readonly ShareVerse[], options?: ShareOptions): Promise<ShareResult>;
  rangeLink(from: VerseKey, to: VerseKey): string;
  copyRange(from: VerseKey, to: VerseKey, verses: readonly ShareVerse[], options?: ShareOptions): Promise<boolean>;
  copyLink(link: string): Promise<boolean>;
}

function sessionMembers(session: ReturnType<typeof createReaderSession>) {
  return {
    get browseMode() {
      return session.browseMode;
    },
    get browseSurah() {
      return session.browseSurah;
    },
    get browseAyah() {
      return session.browseAyah;
    },
    get browseJuz() {
      return session.browseJuz;
    },
    get browsePage() {
      return session.browsePage;
    },
    setBrowse: (browse: BrowseMode) => session.setBrowse(browse),
    get current() {
      return session.current;
    },
    get openNote() {
      return session.openNote;
    },
    toggleNote: (key: VerseKey) => session.toggleNote(key),
    setCurrent: (num: number) => session.setCurrent(num),
    openVerse: (num: number) => session.openVerse(num),
    markRead: (num: number, n: number, sourceId?: string) => session.markRead(num, n, sourceId),
    get position() {
      return session.position;
    },
    setPosition: (position: ReaderPositionState | null) => session.setPosition(position),
    setLastReadAnchor: (anchor: LastReadAnchor) => session.setLastReadAnchor(anchor),
    get pendingAnchor() {
      return session.pendingAnchor;
    },
    setPendingAnchor: (anchor: LastReadAnchor | null) => session.setPendingAnchor(anchor),
    consumePendingAnchor: () => session.consumePendingAnchor(),
  };
}

function settingsMembers(settings: ReturnType<typeof createReaderSettings>) {
  return {
    get arabicSizePx() {
      return settings.arabicSizePx;
    },
    bigger: () => settings.bigger(),
    smaller: () => settings.smaller(),
    get arabicFont() {
      return settings.arabicFont;
    },
    setArabicFont: (id: ArabicFontId) => settings.setArabicFont(id),
    get arabicScript() {
      return settings.arabicScript;
    },
    setArabicScript: (id: QuranSourceId) => settings.setArabicScript(id),
    get translationSizePx() {
      return settings.translationSizePx;
    },
    growTranslation: () => settings.growTranslation(),
    shrinkTranslation: () => settings.shrinkTranslation(),
    get translationFamily() {
      return settings.translationFamily;
    },
    setTranslationFamily: (family: TranslationFamily) => settings.setTranslationFamily(family),
    get mode() {
      return settings.mode;
    },
    get isVerseMode() {
      return settings.isVerseMode;
    },
    get isReadingMode() {
      return settings.isReadingMode;
    },
    setMode: (mode: ReaderMode) => settings.setMode(mode),
  };
}

export function createReader(): ReaderApi {
  const core = createReaderCore();
  const persistence = createReaderPersistence(core);
  const session = createReaderSession(core, persistence);
  const settings = createReaderSettings(core, persistence);
  const annotations = createAnnotations(core, persistence);
  const verseCache = createVerseCache(core);
  const share = createReaderShare();

  const api = {
    hydrate: (modeOverride?: ReaderMode) => persistence.hydrate(modeOverride),
    dispose: () => persistence.dispose(),
    getNote: (key: VerseKey) => annotations.getNote(key),
    setNote: (key: VerseKey, v: string, sourceId: string | null = null) => annotations.setNote(key, v, sourceId),
    getNoteMeta: (key: VerseKey) => annotations.getNoteMeta(key),
    get noteEntries() {
      return annotations.noteEntries;
    },
    removeNote: (key: VerseKey) => annotations.removeNote(key),
    restoreNote: (key: VerseKey, snapshot: NoteSnapshot) => annotations.restoreNote(key, snapshot),
    syncNotes: () => annotations.syncNotes(),
    get lastRead() {
      return annotations.lastRead;
    },
    get hasLastRead() {
      return annotations.hasLastRead;
    },
    get lastReadRef() {
      return annotations.lastReadRef;
    },
    get lastReadAnchor() {
      return annotations.lastReadAnchor;
    },
    progressFor: (num: number) => annotations.progressFor(num),
    versesFor: (num: number) => verseCache.versesFor(num),
    seedAyahs: (ayahs: Parameters<ReaderApi["seedAyahs"]>[0]) => verseCache.seedAyahs(ayahs),
    refreshFromWorker: (num: number) => verseCache.refreshFromWorker(num),
    copyVerse: (key: VerseKey, text: string) => share.copyVerse(key, text),
    shareVerse: (key: VerseKey, text: string) => share.shareVerse(key, text),
    shareRange: (from: VerseKey, to: VerseKey, verses: readonly ShareVerse[], options?: ShareOptions) =>
      share.shareRange(from, to, verses, options),
    rangeLink: (from: VerseKey, to: VerseKey) => share.rangeLink(from, to),
    copyRange: (from: VerseKey, to: VerseKey, verses: readonly ShareVerse[], options?: ShareOptions) =>
      share.copyRange(from, to, verses, options),
    copyLink: (link: string) => share.copyLink(link),
  };

  Object.defineProperties(api, Object.getOwnPropertyDescriptors(sessionMembers(session)));
  Object.defineProperties(api, Object.getOwnPropertyDescriptors(settingsMembers(settings)));

  return api as ReaderApi;
}

export const reader: ReaderApi = createReader();
