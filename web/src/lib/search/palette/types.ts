import type { Path } from "$app/types";

import type { IconName } from "#lib/components/icon/icons.js";
import type { QuranData } from "#lib/data/quran-data.js";
import type { TranslationDirection } from "#lib/data/quran-types.js";
import type { SurahRouteContext } from "#lib/data/quran.js";
import type { Highlight } from "#lib/quran/search/types.js";

export interface PaletteGroup {
  id: string;
  label: string;
  order: number;
}

export interface PaletteEntry {
  id: string;
  sourceId: string;
  groupId: string;
  label: string;
  detail?: string;
  arabic?: string;
  preview?: { text: string; highlights: readonly Highlight[]; dir?: TranslationDirection };
  icon: IconName;
  score: number;
  href?: Path;
  run?: () => void;
  keepOpen?: boolean;
  dedupeKey?: string;
}

import type { ParsedQuery as ParsedQueryType } from "#lib/search/nav/parse.js";

export type ParsedQuery = ParsedQueryType;

export interface PaletteQuery {
  parsed: ParsedQuery;
  routeContext: SurahRouteContext;
  quranData: QuranData;
  limit: number;
}

export interface PaletteSource {
  id: string;
  groups: readonly PaletteGroup[];
  limit?: number;
  enabled?(query: PaletteQuery): boolean;
  entries?(query: PaletteQuery): PaletteEntry[];
  search?(query: PaletteQuery, signal: AbortSignal): Promise<PaletteEntry[]>;
}
