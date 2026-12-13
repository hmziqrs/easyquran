import { batch, signal } from "nsh";
import { EqQuran } from "eq-native";

import { asRecord, numberOf, records, stringOf, surahList, type SurahInfo } from "../browse/data";
import type { Highlight } from "./highlight";

export const QURAN_SECTION = "quran";
export const PAGE_SIZE = 20;
export const MIN_QUERY = 3;
const SURAH_SUGGESTIONS = 5;
const ARABIC_LETTERS = /[\u{600}-\u{6FF}]/u;

export interface SearchHit {
  key: string;
  surah: number;
  ayah: number;
  text: string;
  highlights: Highlight[];
}

export interface SearchSection {
  id: string;
  hits: SearchHit[];
  total: number;
  loading: boolean;
  failed: boolean;
}

export interface SearchSource {
  id: string;
  name: string;
}

export type SearchPhase = "idle" | "tooShort" | "ready";

interface SearchPage {
  total: number;
  hits: SearchHit[];
}

function decodeHighlights(value: unknown): Highlight[] {
  const out: Highlight[] = [];
  for (const row of records(value)) {
    const start = numberOf(row, "start");
    const end = numberOf(row, "end");
    if (start !== null && end !== null) out.push({ start, end });
  }
  return out;
}

function decodePage(value: unknown): SearchPage {
  const page = asRecord(value);
  if (page === null) return { total: 0, hits: [] };
  const hits: SearchHit[] = [];
  for (const row of records(page["results"])) {
    const surah = numberOf(row, "surah");
    const ayah = numberOf(row, "ayah");
    const text = stringOf(row, "text");
    if (surah === null || ayah === null || text === null) continue;
    hits.push({
      key: stringOf(row, "key") ?? `${surah}:${ayah}`,
      surah,
      ayah,
      text,
      highlights: decodeHighlights(row["highlights"]),
    });
  }
  return { total: numberOf(page, "total") ?? hits.length, hits };
}

export function isArabicQuery(query: string): boolean {
  return ARABIC_LETTERS.test(query);
}

export function translationSources(installed: readonly string[]): SearchSource[] {
  const out: SearchSource[] = [];
  for (const id of installed) {
    const entry = asRecord(EqQuran.translation(id));
    if (entry === null || entry["isTafsir"] === true || stringOf(entry, "direction") === "rtl") continue;
    out.push({ id, name: stringOf(entry, "name") ?? id });
  }
  return out;
}

export function sourceName(sources: readonly SearchSource[], id: string): string {
  return sources.find((source) => source.id === id)?.name ?? id;
}

function surahMatches(surah: SurahInfo, needle: string): boolean {
  if (String(surah.num) === needle) return true;
  return [surah.name, surah.transliteration, surah.slug, surah.meaning, surah.arabic].some((field) =>
    field.toLowerCase().includes(needle),
  );
}

export function surahSuggestions(query: string): SurahInfo[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return [];
  return surahList()
    .filter((surah) => surahMatches(surah, needle))
    .slice(0, SURAH_SUGGESTIONS);
}

async function fetchPage(id: string, query: string, offset: number): Promise<SearchPage> {
  if (id === QURAN_SECTION) return decodePage(await EqQuran.search(query, null, PAGE_SIZE, offset));
  return decodePage(await EqQuran.searchTranslation(id, query, PAGE_SIZE, offset));
}

function emptySection(id: string): SearchSection {
  return { id, hits: [], total: 0, loading: true, failed: false };
}

export function createSearchEngine() {
  const phase = signal<SearchPhase>("idle");
  const sections = signal<SearchSection[]>([]);
  const activeQuery = signal("");
  let generation = 0;

  function patch(id: string, change: (section: SearchSection) => SearchSection): void {
    sections.update((list) => list.map((section) => (section.id === id ? change(section) : section)));
  }

  async function fill(id: string, query: string, offset: number, mine: number): Promise<void> {
    try {
      const page = await fetchPage(id, query, offset);
      if (mine !== generation) return;
      patch(id, (section) => ({
        ...section,
        hits: [...section.hits.slice(0, offset), ...page.hits],
        total: page.total,
        loading: false,
        failed: false,
      }));
    } catch {
      if (mine !== generation) return;
      patch(id, (section) => ({ ...section, loading: false, failed: true }));
    }
  }

  function settle(next: SearchPhase): void {
    batch(() => {
      phase.set(next);
      sections.set([]);
    });
  }

  function run(rawQuery: string, translations: readonly string[]): void {
    generation += 1;
    const mine = generation;
    const query = rawQuery.trim();
    activeQuery.set(query);
    if (query === "") {
      settle("idle");
      return;
    }
    if ([...query].length < MIN_QUERY) {
      settle("tooShort");
      return;
    }
    const ids = isArabicQuery(query) ? [QURAN_SECTION] : [QURAN_SECTION, ...translations];
    batch(() => {
      phase.set("ready");
      sections.set(ids.map(emptySection));
    });
    for (const id of ids) void fill(id, query, 0, mine);
  }

  function loadMore(id: string): void {
    const section = sections().find((entry) => entry.id === id);
    if (section === undefined || section.loading || section.hits.length >= section.total) return;
    patch(id, (entry) => ({ ...entry, loading: true }));
    void fill(id, activeQuery(), section.hits.length, generation);
  }

  function retry(id: string): void {
    patch(id, (entry) => ({ ...entry, loading: true, failed: false }));
    void fill(id, activeQuery(), 0, generation);
  }

  return { phase, sections, activeQuery, run, loadMore, retry };
}

export type SearchEngine = ReturnType<typeof createSearchEngine>;
