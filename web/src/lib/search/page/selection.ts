import { chunk } from "es-toolkit";

import type { TranslationCatalogueEntry } from "#lib/data/quran-types.js";
import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";

export const SEARCH_BATCH_SIZE = 3;

export interface DefaultSelectionInput {
  readonly urlT: readonly string[];
  readonly persisted: readonly string[];
  readonly lastReadSourceId: string | undefined;
  readonly stackedIds: readonly string[];
}

function isSearchable(id: string, catalogueById: ReadonlyMap<string, TranslationCatalogueEntry>): boolean {
  return catalogueById.get(id)?.direction === "ltr";
}

export function resolveDefaultSelection(input: DefaultSelectionInput): string[] {
  if (input.urlT.length > 0) return [...input.urlT];

  const persisted = input.persisted.filter((id) => isSearchable(id, TRANSLATION_CATALOGUE_BY_ID));
  if (persisted.length > 0) return persisted;

  if (input.lastReadSourceId !== undefined && isSearchable(input.lastReadSourceId, TRANSLATION_CATALOGUE_BY_ID)) {
    return [input.lastReadSourceId];
  }

  const stacked = input.stackedIds.find((id) => isSearchable(id, TRANSLATION_CATALOGUE_BY_ID));
  return stacked === undefined ? [] : [stacked];
}

export interface SearchPartition {
  searchable: string[];
  disabled: string[];
}

export function partitionSearchable(
  ids: readonly string[],
  catalogueById: ReadonlyMap<string, TranslationCatalogueEntry>,
): SearchPartition {
  const searchable: string[] = [];
  const disabled: string[] = [];
  for (const id of ids) {
    if (isSearchable(id, catalogueById)) searchable.push(id);
    else if (catalogueById.has(id)) disabled.push(id);
  }
  return { searchable, disabled };
}

export function batchPlan<T>(items: readonly T[], size: number): T[][] {
  if (size < 1 || items.length === 0) return [];
  return chunk(items, size);
}
