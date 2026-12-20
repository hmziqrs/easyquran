import type { WordCoordinate, WordEntry, WordKey, WordSource } from "./types.ts";
import { wordKey } from "./types.ts";

const tables = new Map<string, Promise<ReadonlyMap<WordKey, WordEntry>>>();

export function loadWordTable(source: WordSource, surah: number): Promise<ReadonlyMap<WordKey, WordEntry>> {
  const cacheKey = `${source.id}:${surah}`;
  const cached = tables.get(cacheKey);
  if (cached !== undefined) return cached;
  const pending = source.load(surah);
  tables.set(cacheKey, pending);
  void pending.catch(() => {
    tables.delete(cacheKey);
  });
  return pending;
}

export function lookupWord(table: ReadonlyMap<WordKey, WordEntry>, coordinate: WordCoordinate): WordEntry | undefined {
  return table.get(wordKey(coordinate));
}

export function clearWordTables(): void {
  tables.clear();
}
