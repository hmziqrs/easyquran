import { loadQuranData } from "#lib/data/quran-data-client.js";
import type { QuranData } from "#lib/data/quran-data.js";
import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
import { quranSearch } from "#lib/quran/search.js";
import { containsArabicScript } from "#lib/quran/search/normalize-latin.js";
import { DEFAULT_LIMIT, DEFAULT_OFFSET, MAX_OFFSET, MIN_QUERY_LEN } from "#lib/quran/search/normalize.js";
import {
  searchHitAnchorAyah,
  searchHitSurah,
  searchHitText,
  type SearchHit,
  type TranslationSearchHit,
} from "#lib/quran/search/types.js";
import type { AyahCoordinateValidator } from "#lib/quran/wire.js";
import { quranWorker } from "#lib/quran/worker-client.js";
import { isNavCandidate, matchNav, splitPlaceToken } from "#lib/search/nav/match.js";
import type { NavMatch } from "#lib/search/nav/types.js";
import { searchRecents } from "#lib/stores/search-recents.svelte.js";
import { searchSelection } from "#lib/stores/search-selection.svelte.js";
import { storageReport } from "#lib/stores/storage-report.svelte.js";

import { batchPlan, partitionSearchable, SEARCH_BATCH_SIZE } from "./selection";
import { MAX_SUGGESTIONS, suggestSurahs } from "./surah-suggest";
import type { SectionHit, SectionState, SurahSuggestion } from "./types";

export type { SectionGate, SectionHit, SectionPhase, SectionState, SurahSuggestion } from "./types";

export const ARABIC_SECTION_ID = "arabic";

const SEARCH_DEBOUNCE_MS = 140;
const NAV_LIMIT = 18;

function refines(prev: string, next: string): boolean {
  return next.startsWith(prev) || prev.startsWith(next);
}

export interface SearchEngine {
  get inputQuery(): string;
  set inputQuery(value: string);
  readonly committedQuery: string;
  readonly searching: boolean;
  readonly sections: ReadonlyMap<string, SectionState>;
  readonly sectionList: readonly SectionState[];
  readonly surahSuggestions: readonly SurahSuggestion[];
  readonly navSuggestions: readonly NavMatch[];
  run(query: string): void;
  runWhole(query: string): void;
  loadMore(sectionId: string): void;
  retry(sectionId: string): void;
  onArtifactsChanged(): void;
  dispose(): void;
}

function makeSection(id: string, kind: "arabic" | "translation"): SectionState {
  return {
    id,
    kind,
    phase: "loading",
    gate: null,
    hits: [],
    total: 0,
    offset: DEFAULT_OFFSET,
    limit: DEFAULT_LIMIT,
  };
}

function arabicHitToSectionHit(hit: SearchHit): SectionHit {
  return {
    surah: searchHitSurah(hit),
    ayah: searchHitAnchorAyah(hit),
    text: searchHitText(hit),
    highlights: hit.highlights,
  };
}

function translationHitToSectionHit(hit: TranslationSearchHit): SectionHit {
  return {
    surah: hit.ayah.surah,
    ayah: hit.ayah.ayah,
    text: hit.ayah.text,
    highlights: hit.highlights,
  };
}

class Engine implements SearchEngine {
  inputQuery = $state("");
  committedQuery = $state("");
  searching = $state(false);
  sectionList = $state.raw<readonly SectionState[]>([]);
  surahSuggestions = $state.raw<SurahSuggestion[]>([]);
  navSuggestions = $state.raw<readonly NavMatch[]>([]);

  #sections = new Map<string, SectionState>();

  #seq = 0;
  #typing: string | null = null;
  #timer: ReturnType<typeof setTimeout> | null = null;
  #dataPromise: Promise<QuranData> | null = null;

  #syncSections(): void {
    this.sectionList = [...this.#sections.values()];
  }

  get sections(): ReadonlyMap<string, SectionState> {
    return this.#sections;
  }

  run(query: string): void {
    this.inputQuery = query;
    if (this.#timer !== null) clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      this.#timer = null;
      void this.#commit(query);
    }, SEARCH_DEBOUNCE_MS);
  }

  runWhole(query: string): void {
    this.#typing = null;
    this.run(query);
  }

  async #commit(rawQuery: string): Promise<void> {
    const query = rawQuery.trim();
    const seq = ++this.#seq;
    this.committedQuery = query;
    if (query.length >= MIN_QUERY_LEN) {
      const prev = this.#typing !== null && refines(this.#typing, query) ? this.#typing : undefined;
      searchRecents.record(query, undefined, prev);
      this.#typing = query;
    } else {
      this.#typing = null;
    }
    this.surahSuggestions = [];
    this.navSuggestions = [];
    if (query.length < MIN_QUERY_LEN) {
      this.#sections = new Map();
      this.#syncSections();
      this.searching = false;
      if (isNavCandidate(query)) void this.#suggest(query, seq);
      return;
    }
    this.searching = true;
    const arabicOnly = containsArabicScript(query);
    const sections = new Map<string, SectionState>();
    sections.set(ARABIC_SECTION_ID, makeSection(ARABIC_SECTION_ID, "arabic"));
    const { searchable } = partitionSearchable(searchSelection.ids, TRANSLATION_CATALOGUE_BY_ID);
    const cachedIds: string[] = [];
    for (const id of searchable) {
      if (!this.#isCached(id)) continue;
      cachedIds.push(id);
      const section = makeSection(id, "translation");
      if (arabicOnly) {
        section.phase = "gated";
        section.gate = "arabic";
      }
      sections.set(id, section);
    }
    this.#sections = sections;
    this.#syncSections();
    void this.#suggest(query, seq);
    await Promise.all([
      this.#fetchInto(ARABIC_SECTION_ID, DEFAULT_OFFSET, seq, query),
      this.#runBatches(query, cachedIds, seq, arabicOnly),
    ]);
    if (seq !== this.#seq) return;
    this.searching = false;
  }

  async #runBatches(query: string, ids: readonly string[], seq: number, arabicOnly: boolean): Promise<void> {
    if (arabicOnly || ids.length === 0) return;
    const validator = await this.#validator();
    if (seq !== this.#seq) return;
    for (const batch of batchPlan(ids, SEARCH_BATCH_SIZE)) {
      if (seq !== this.#seq) return;
      await Promise.allSettled(batch.map((id) => this.#fetchInto(id, DEFAULT_OFFSET, seq, query, validator)));
    }
  }

  async #fetchInto(
    sectionId: string,
    offset: number,
    seq: number,
    query: string = this.committedQuery,
    validator?: AyahCoordinateValidator,
  ): Promise<void> {
    try {
      if (sectionId === ARABIC_SECTION_ID) {
        const response = await quranSearch(query, { offset, limit: DEFAULT_LIMIT });
        if (seq !== this.#seq) return;
        this.#applyHits(
          sectionId,
          response.results.map((hit) => arabicHitToSectionHit(hit)),
          response.total,
          offset,
        );
        return;
      }
      const validate = validator ?? (await this.#validator());
      if (seq !== this.#seq) return;
      const response = await quranWorker.searchTranslation(
        sectionId,
        query,
        { offset, limit: DEFAULT_LIMIT },
        validate,
      );
      if (seq !== this.#seq) return;
      this.#applyHits(
        sectionId,
        response.results.map((hit) => translationHitToSectionHit(hit)),
        response.total,
        offset,
      );
    } catch {
      if (seq !== this.#seq) return;
      this.#failSection(sectionId);
    }
  }

  #patchSection(sectionId: string, patch: Partial<SectionState>): void {
    const section = this.#sections.get(sectionId);
    if (!section) return;
    this.#sections.set(sectionId, { ...section, ...patch });
    this.#syncSections();
  }

  #applyHits(sectionId: string, hits: readonly SectionHit[], total: number, offset: number): void {
    const section = this.#sections.get(sectionId);
    if (!section) return;
    this.#patchSection(sectionId, {
      hits: [...section.hits, ...hits],
      total,
      offset: Math.max(section.offset, offset + hits.length),
      phase: "done",
      gate: null,
    });
  }

  #failSection(sectionId: string): void {
    const section = this.#sections.get(sectionId);
    if (!section || section.phase === "gated") return;
    this.#patchSection(sectionId, { phase: "error" });
  }

  async #suggest(query: string, seq: number): Promise<void> {
    try {
      const data = await this.#ensureData();
      if (seq !== this.#seq) return;
      const { place, text } = splitPlaceToken(query);
      if (place !== null && text.length === 0) {
        this.surahSuggestions = data.surahs
          .filter((entry) => entry.place === place)
          .slice(0, MAX_SUGGESTIONS)
          .map((entry) => ({
            num: entry.num,
            name: entry.name,
            transliteration: entry.transliteration,
            arabic: entry.arabic,
            meaning: entry.meaning,
            score: 0,
          }));
      } else {
        const ranked = suggestSurahs(data.surahs, text);
        this.surahSuggestions = place === null ? ranked : ranked.filter((s) => data.surahByNum(s.num)?.place === place);
      }
      this.navSuggestions = matchNav(data, query, NAV_LIMIT);
    } catch {
      this.surahSuggestions = [];
      this.navSuggestions = [];
    }
  }

  async #validator(): Promise<AyahCoordinateValidator> {
    const data = await this.#ensureData();
    return (globalIndex, surah, ayah) => data.globalIndexOf(surah, ayah) === globalIndex;
  }

  #ensureData(): Promise<QuranData> {
    if (this.#dataPromise === null) {
      const promise = loadQuranData();
      void promise.catch(() => {
        if (this.#dataPromise === promise) this.#dataPromise = null;
      });
      this.#dataPromise = promise;
    }
    return this.#dataPromise;
  }

  #isCached(id: string): boolean {
    return storageReport.artifacts.some((artifact) => artifact.id === id);
  }

  loadMore(sectionId: string): void {
    const section = this.#sections.get(sectionId);
    if (!section || section.phase !== "done") return;
    if (section.offset >= MAX_OFFSET) return;
    if (section.offset >= section.total) return;
    const seq = this.#seq;
    const nextOffset = Math.min(section.offset, MAX_OFFSET);
    this.#patchSection(sectionId, { phase: "more" });
    void this.#fetchInto(sectionId, nextOffset, seq);
  }

  retry(sectionId: string): void {
    const section = this.#sections.get(sectionId);
    if (!section || section.phase !== "error") return;
    const seq = this.#seq;
    this.#patchSection(sectionId, {
      phase: section.hits.length > 0 ? "more" : "loading",
    });
    void this.#fetchInto(sectionId, section.offset, seq);
  }

  onArtifactsChanged(): void {
    const query = this.committedQuery;
    if (query.length < MIN_QUERY_LEN || containsArabicScript(query)) return;
    const seq = this.#seq;
    const { searchable } = partitionSearchable(searchSelection.ids, TRANSLATION_CATALOGUE_BY_ID);
    for (const id of searchable) {
      if (this.#sections.has(id)) continue;
      if (!this.#isCached(id)) continue;
      this.#sections.set(id, makeSection(id, "translation"));
      void this.#fetchInto(id, DEFAULT_OFFSET, seq);
    }
    this.#syncSections();
  }

  dispose(): void {
    if (this.#timer !== null) {
      clearTimeout(this.#timer);
      this.#timer = null;
    }
    this.#seq += 1;
    this.searching = false;
  }
}

export function createSearchEngine(): SearchEngine {
  return new Engine();
}
