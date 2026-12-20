import { loadQuranData } from "#lib/data/quran-data-client.js";
import type { QuranData } from "#lib/data/quran-data.js";
import type { SurahRouteContext } from "#lib/data/quran.js";
import { storageReport } from "#lib/stores/storage-report.svelte.js";

import { parseQuery } from "./query";
import {
  DEFAULT_SOURCE_LIMIT,
  asyncSources,
  collectAsyncEntries,
  collectSyncEntries,
  dedupeEntries,
  sectionsFor,
  type PaletteSection,
} from "./registry";
import type { PaletteEntry, PaletteQuery } from "./types";

export const SEARCH_DEBOUNCE_MS = 140;

export interface PaletteEngineInput {
  query: () => string;
  open: () => boolean;
  routeContext: () => SurahRouteContext;
}

export interface PaletteEngine {
  readonly ready: boolean;
  readonly catalogueFailed: boolean;
  readonly searching: boolean;
  readonly failedSources: readonly string[];
  readonly entries: readonly PaletteEntry[];
  readonly sections: readonly PaletteSection[];
}

export function createPaletteEngine(input: PaletteEngineInput): PaletteEngine {
  let quranData = $state<QuranData | null>(null);
  let asyncEntries = $state<PaletteEntry[]>([]);
  let searching = $state(false);
  let failedSources = $state<string[]>([]);
  let catalogueFailed = $state(false);

  const parsed = $derived(parseQuery(input.query()));
  const paletteQuery = $derived.by<PaletteQuery | null>(() => {
    const data = quranData;
    if (!data) return null;
    return {
      parsed,
      routeContext: input.routeContext(),
      quranData: data,
      limit: DEFAULT_SOURCE_LIMIT,
    };
  });

  const syncEntries = $derived(paletteQuery ? collectSyncEntries(paletteQuery) : []);
  const entries = $derived(dedupeEntries([...syncEntries, ...asyncEntries]));
  const sections = $derived(sectionsFor(entries));

  $effect(() => {
    if (!input.open() || quranData) return;
    catalogueFailed = false;
    void loadQuranData()
      .then((data) => {
        quranData = data;
      })
      .catch(() => {
        catalogueFailed = true;
      });
  });

  $effect(() => {
    const query = paletteQuery;
    void storageReport.artifacts;
    const reset = (): void => {
      asyncEntries = [];
      searching = false;
      failedSources = [];
    };

    if (!input.open() || !query || asyncSources(query).length === 0) {
      reset();
      return undefined;
    }

    reset();
    searching = true;

    const controller = new AbortController();
    const timer = setTimeout(() => {
      void collectAsyncEntries(query, controller.signal)
        .then((result) => {
          if (controller.signal.aborted) return;
          asyncEntries = result.entries;
          failedSources = result.failed;
        })
        .finally(() => {
          if (!controller.signal.aborted) searching = false;
        });
    }, SEARCH_DEBOUNCE_MS);

    return () => {
      controller.abort();
      clearTimeout(timer);
      searching = false;
    };
  });

  return {
    get ready() {
      return quranData !== null;
    },
    get catalogueFailed() {
      return catalogueFailed;
    },
    get searching() {
      return searching;
    },
    get failedSources() {
      return failedSources;
    },
    get entries() {
      return entries;
    },
    get sections() {
      return sections;
    },
  };
}
