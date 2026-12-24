import { EqQuran, type ScopeKind } from "eq-native";

import { getSync, PlatformStore, SyncStore } from "../../stores/app";
import { cameFromReader, consumeEntry, noteRoute, resumeThreadOf, type ResumeThread } from "../../stores/entry";
import { asList, asRecord, num } from "./data";
import { plainText, type ReaderRow, type VerseData } from "./model";

const MIN_DWELL_MS = 150;
const MS_PER_LETTER = 10;
const FALLBACK_LETTERS = 56;
const REPEAT_GAP_MS = 30_000;
const CURSOR_DELAY_MS = 500;
const SETTLE_MS = 800;
const ARABIC_LETTER = /[\u0621-\u064A\u0671-\u06D3]/g;

export interface ViewableRow {
  item: ReaderRow;
  index: number;
}

export interface EnterRequest {
  path: string;
  kind: ScopeKind;
  number: number;
  surah: number;
  ayah: number;
  exact: boolean;
  sourceId: string | null;
}

interface Watch {
  verse: VerseData;
  index: number;
  since: number;
  whole: boolean;
}

export async function enterReader(request: EnterRequest): Promise<ResumeThread | null> {
  noteRoute(request.path);
  const target = {
    scope: `${request.kind}:${request.number}`,
    surah: request.surah,
    ayah: request.ayah,
    exact: request.exact,
    sourceId: request.sourceId,
  };
  const result = asRecord(await getSync().enter(target, consumeEntry(), cameFromReader()));
  if (result?.resumed !== true) return null;
  return resumeThreadOf(result.thread);
}

function versesOf(row: ReaderRow): VerseData[] {
  if (row.kind === "verse") return [row.verse];
  if (row.kind === "flow") return row.verses;
  return [];
}

function dwellFloorMs(verse: VerseData): number {
  const letters = plainText(verse).match(ARABIC_LETTER)?.length ?? 0;
  return Math.max(MIN_DWELL_MS, (letters || FALLBACK_LETTERS) * MS_PER_LETTER);
}

function anchorOf(surah: number, ayah: number): { localPage: number; ratio: number } | null {
  for (const item of asList(EqQuran.surahPages(surah))) {
    const page = asRecord(item);
    const start = num(page, "startAyah");
    const end = num(page, "endAyah");
    if (ayah >= start && ayah <= end) return { localPage: num(page, "localPage"), ratio: (ayah - start) / (end - start + 1) };
  }
  return null;
}

export function createReadingTracker(options: { anchored: boolean; sourceId: () => string | null }) {
  const counted = new Map<string, number>();
  let visible = new Map<string, Watch>();
  let top: VerseData | null = null;
  let moved: VerseData | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let active = false;
  let quietUntil = 0;
  let tail: Promise<unknown> = Promise.resolve();

  function send(call: () => Promise<unknown>): void {
    if (!SyncStore.ready()) return;
    tail = tail.then(call).catch((error: unknown) => PlatformStore.breadcrumb(`reading not saved: ${String(error)}`));
  }

  function count(watch: Watch): void {
    const now = Date.now();
    if (now - watch.since < dwellFloorMs(watch.verse)) return;
    const last = counted.get(watch.verse.key);
    if (last !== undefined && now - last < REPEAT_GAP_MS) return;
    counted.set(watch.verse.key, now);
    send(() => getSync().noteRead(watch.verse.surah, watch.verse.ayah));
  }

  function report(): void {
    clearTimeout(timer);
    const verse = moved;
    moved = null;
    if (verse === null) return;
    const sourceId = options.sourceId();
    send(async () => {
      await getSync().cursor(verse.surah, verse.ayah, sourceId);
      if (!options.anchored) return;
      const anchor = anchorOf(verse.surah, verse.ayah);
      if (anchor !== null) await getSync().anchor(anchor.localPage, anchor.ratio);
    });
  }

  function follow(verse: VerseData): void {
    if (verse.key === top?.key) return;
    top = verse;
    if (!active || Date.now() < quietUntil) return;
    moved = verse;
    clearTimeout(timer);
    timer = setTimeout(report, CURSOR_DELAY_MS);
  }

  return {
    viewable(rows: readonly ViewableRow[]): void {
      const now = Date.now();
      const next = new Map<string, Watch>();
      let first: { verse: VerseData; index: number } | null = null;
      for (const { item, index } of rows) {
        const verses = versesOf(item);
        for (const verse of verses) {
          const since = visible.get(verse.key)?.since ?? now;
          next.set(verse.key, { verse, index, since, whole: item.kind === "verse" });
        }
        const head = verses[0];
        if (head !== undefined && (first === null || index < first.index)) first = { verse: head, index };
      }
      if (first === null) return;
      if (active) {
        for (const watch of visible.values()) {
          if (watch.index < first.index && !next.has(watch.verse.key)) count(watch);
        }
      }
      visible = next;
      follow(first.verse);
    },
    hold(): void {
      quietUntil = Date.now() + SETTLE_MS;
      moved = null;
      clearTimeout(timer);
    },
    reset(): void {
      visible = new Map();
      top = null;
      this.hold();
    },
    resume(): void {
      const now = Date.now();
      active = true;
      quietUntil = now + SETTLE_MS;
      for (const watch of visible.values()) watch.since = now;
    },
    pause(): void {
      if (!active) return;
      for (const watch of visible.values()) {
        if (watch.whole) count(watch);
      }
      report();
      active = false;
    },
    drop(): void {
      active = false;
      moved = null;
      clearTimeout(timer);
      counted.clear();
    },
  };
}
