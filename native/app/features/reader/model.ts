import { EqQuran, EqRoutes, type ReaderRoute, type ScopeKind } from "eq-native";
import type { AyahSegment, TajweedClass } from "../../ui";
import { plainSegments } from "../../ui";
import { ornamentSegment } from "../../ui/ArabicAyah";
import {
  asList,
  asRecord,
  catalogueEntry,
  describeError,
  num,
  optStr,
  str,
  surahInfo,
  TAJWEED_SOURCE,
  translationLabel,
} from "./data";
import type { ReaderMode } from "./prefs";

export interface VerseData {
  key: string;
  surah: number;
  ayah: number;
  globalIndex: number;
  body: string;
  script: string;
  sajda: string | null;
}

export interface LaneData {
  sourceId: string;
  name: string;
  text: string;
  rtl: boolean;
}

export interface HeaderRow {
  kind: "header";
  key: string;
  surah: number;
  opener: string | null;
}

export interface VerseRow {
  kind: "verse";
  key: string;
  verse: VerseData;
  lanes: LaneData[];
}

export interface FlowRow {
  kind: "flow";
  key: string;
  surah: number;
  page: number;
  verses: VerseData[];
}

export type ReaderRow = HeaderRow | VerseRow | FlowRow;

export interface GroupData {
  surah: number;
  opener: string | null;
  verses: VerseData[];
}

export type Failure = "notDownloaded" | "network" | "data";

export interface LoadedScope {
  groups: GroupData[];
  arabicSource: string;
  fellBack: boolean;
  lanes: Map<string, Map<string, string>>;
  failedLanes: string[];
}

export type LoadResult = { ok: true; scope: LoadedScope } | { ok: false; failure: Failure; message: string };

function verseOf(value: unknown): VerseData | null {
  const record = asRecord(value);
  if (record === null) return null;
  return {
    key: str(record, "key"),
    surah: num(record, "surah"),
    ayah: num(record, "ayah"),
    globalIndex: num(record, "globalIndex"),
    body: str(record, "body"),
    script: str(record, "script"),
    sajda: optStr(record, "sajda"),
  };
}

function groupsOf(arabic: unknown): GroupData[] | null {
  const record = asRecord(arabic);
  if (record === null || typeof record.error === "string") return null;
  const groups: GroupData[] = [];
  for (const item of asList(record.groups)) {
    const group = asRecord(item);
    if (group === null) continue;
    const verses: VerseData[] = [];
    for (const raw of asList(group.verses)) {
      const verse = verseOf(raw);
      if (verse !== null) verses.push(verse);
    }
    groups.push({ surah: num(group, "surah"), opener: optStr(group, "opener"), verses });
  }
  return groups;
}

function arabicError(arabic: unknown): string {
  return optStr(asRecord(arabic), "error") ?? "";
}

function failureOf(message: string): Failure {
  const lower = message.toLowerCase();
  if (lower.includes("not on device")) return "notDownloaded";
  if (lower.includes("network") || lower.includes("http") || lower.includes("offline")) return "network";
  return "data";
}

function lanesOf(value: unknown): { lanes: Map<string, Map<string, string>>; failed: string[] } {
  const lanes = new Map<string, Map<string, string>>();
  const failed: string[] = [];
  for (const item of asList(value)) {
    const lane = asRecord(item);
    const id = str(lane, "sourceId");
    if (lane === null || id === "") continue;
    if (typeof lane.error === "string") {
      failed.push(id);
      continue;
    }
    const byKey = new Map<string, string>();
    for (const raw of asList(lane.ayahs)) {
      const ayah = asRecord(raw);
      byKey.set(str(ayah, "key"), str(ayah, "text"));
    }
    lanes.set(id, byKey);
  }
  return { lanes, failed };
}

export async function loadScope(kind: ScopeKind, number: number, arabic: string, translations: readonly string[]): Promise<LoadResult> {
  try {
    const first = asRecord(await EqQuran.readScope(kind, number, arabic, [...translations]));
    let groups = groupsOf(first?.arabic);
    let used = arabic;
    let fellBack = false;
    const fallback = EqQuran.defaultSource();
    if (groups === null && arabic !== fallback) {
      const second = asRecord(await EqQuran.readScope(kind, number, fallback, []));
      groups = groupsOf(second?.arabic);
      used = fallback;
      fellBack = groups !== null;
    }
    if (groups === null) {
      const message = arabicError(first?.arabic);
      return { ok: false, failure: failureOf(message), message };
    }
    const { lanes, failed } = lanesOf(first?.translations);
    return { ok: true, scope: { groups, arabicSource: used, fellBack, lanes, failedLanes: failed } };
  } catch (error) {
    const message = describeError(error);
    return { ok: false, failure: failureOf(message), message };
  }
}

function laneRtl(id: string): boolean {
  return catalogueEntry(id)?.direction === "rtl";
}

function lanesFor(scope: LoadedScope, key: string): LaneData[] {
  const out: LaneData[] = [];
  for (const [sourceId, byKey] of scope.lanes) {
    out.push({ sourceId, name: translationLabel(sourceId), text: byKey.get(key) ?? "", rtl: laneRtl(sourceId) });
  }
  return out;
}

function headerFor(group: GroupData): HeaderRow | null {
  const first = group.verses[0];
  if (group.opener === null && first !== undefined && first.ayah !== 1) return null;
  return { kind: "header", key: `h:${group.surah}`, surah: group.surah, opener: group.opener };
}

function pageOf(verse: VerseData): number {
  return num(asRecord(EqQuran.position(verse.surah, verse.ayah)), "page");
}

function flowRows(group: GroupData): FlowRow[] {
  const rows: FlowRow[] = [];
  let current: FlowRow | null = null;
  for (const verse of group.verses) {
    const page = pageOf(verse);
    if (current === null || current.page !== page) {
      current = { kind: "flow", key: `f:${group.surah}:${page}`, surah: group.surah, page, verses: [] };
      rows.push(current);
    }
    current.verses.push(verse);
  }
  return rows;
}

export function buildRows(scope: LoadedScope | null, mode: ReaderMode): ReaderRow[] {
  if (scope === null) return [];
  const rows: ReaderRow[] = [];
  for (const group of scope.groups) {
    const header = headerFor(group);
    if (header !== null) rows.push(header);
    if (mode === "reading") {
      rows.push(...flowRows(group));
      continue;
    }
    for (const verse of group.verses) {
      rows.push({ kind: "verse", key: verse.key, verse, lanes: lanesFor(scope, verse.key) });
    }
  }
  return rows;
}

const TAJWEED_CLASSES = new Set<string>(["h", "s", "l", "n", "p", "m", "o", "q", "c", "f", "w", "i", "a", "u", "d", "b", "g"]);

function tajweedClass(rule: string | null): TajweedClass | null {
  if (rule === null || !TAJWEED_CLASSES.has(rule)) return null;
  return rule as TajweedClass;
}

export function verseSegments(verse: VerseData, tajweed: boolean): AyahSegment[] {
  if (verse.script !== TAJWEED_SOURCE) return plainSegments(verse.body);
  if (!tajweed) return plainSegments(EqQuran.stripTajweed(verse.body));
  const out: AyahSegment[] = [];
  for (const item of asList(EqQuran.tajweedSegments(verse.body))) {
    const segment = asRecord(item);
    out.push({ text: str(segment, "text"), tajweed: tajweedClass(optStr(segment, "rule")) });
  }
  return out;
}

export function plainText(verse: VerseData): string {
  if (verse.script === TAJWEED_SOURCE) return EqQuran.stripTajweed(verse.body);
  return verse.body;
}

export function flowSegments(verses: readonly VerseData[], tajweed: boolean): AyahSegment[] {
  const out: AyahSegment[] = [];
  verses.forEach((verse, at) => {
    out.push(...verseSegments(verse, tajweed), ornamentSegment(verse.ayah));
    if (at < verses.length - 1) out.push({ text: " " });
  });
  return out;
}

export interface WordData {
  text: string;
  meaning: string | null;
  transliteration: string | null;
}

export function wordsOf(verse: VerseData): WordData[] {
  const out: WordData[] = [];
  for (const item of asList(EqQuran.words(plainText(verse), verse.script))) {
    const word = asRecord(item);
    if (word === null || word.word === null || word.word === undefined) continue;
    out.push({ text: str(word, "text"), meaning: optStr(word, "meaning"), transliteration: optStr(word, "transliteration") });
  }
  return out;
}

const translitCache = new Map<string, string>();

export function transliterationLine(verse: VerseData): string {
  const cacheKey = `${verse.script}|${verse.key}`;
  const cached = translitCache.get(cacheKey);
  if (cached !== undefined) return cached;
  const line = wordsOf(verse)
    .map((word) => word.transliteration ?? EqQuran.transliterate(word.text))
    .filter((part) => part !== "")
    .join(" ");
  translitCache.set(cacheKey, line);
  return line;
}

const SCOPE_LIMITS: Record<ScopeKind, number> = { surah: 114, page: 604, juz: 30, hizb: 60 };

export function neighbourPath(route: ReaderRoute, delta: number): string | null {
  const next = route.number + delta;
  if (next < 1 || next > SCOPE_LIMITS[route.kind]) return null;
  return EqRoutes.readerPath({ kind: route.kind, number: next, sourceId: route.sourceId ?? null, mode: route.mode ?? null });
}

export function retargetPath(route: ReaderRoute, sourceId: string | null): string | null {
  return EqRoutes.readerPath({ kind: route.kind, number: route.number, sourceId, ayah: route.ayah ?? null, mode: route.mode ?? null });
}

export function rowIndexOf(rows: readonly ReaderRow[], surah: number, ayah: number): number {
  return rows.findIndex((row) => {
    if (row.kind === "verse") return row.verse.surah === surah && row.verse.ayah === ayah;
    if (row.kind === "flow") return row.verses.some((verse) => verse.surah === surah && verse.ayah === ayah);
    return false;
  });
}

export function surahTitle(n: number): string {
  return surahInfo(n)?.transliteration ?? String(n);
}
