import { groupBy } from "es-toolkit";

import { byScore } from "./scoring";
import type { PaletteEntry, PaletteGroup, PaletteQuery, PaletteSource } from "./types";

export const DEFAULT_SOURCE_LIMIT = 7;

const sources = new Map<string, PaletteSource>();
const groups = new Map<string, PaletteGroup>();

export function registerPaletteSource(source: PaletteSource): void {
  for (const group of source.groups) {
    const existing = groups.get(group.id);
    if (existing && existing.order !== group.order) {
      throw new Error(
        `[palette] group "${group.id}" registered with conflicting order ${existing.order} vs ${group.order}`,
      );
    }
    groups.set(group.id, group);
  }
  sources.set(source.id, source);
}

export function unregisterPaletteSource(id: string): void {
  sources.delete(id);
}

export function paletteSources(): PaletteSource[] {
  return [...sources.values()];
}

export function paletteGroups(): PaletteGroup[] {
  return [...groups.values()].sort((a, b) => a.order - b.order || a.id.localeCompare(b.id));
}

const queryFor = (query: PaletteQuery, source: PaletteSource): PaletteQuery => ({
  ...query,
  limit: source.limit ?? DEFAULT_SOURCE_LIMIT,
});

const isEnabled = (source: PaletteSource, query: PaletteQuery): boolean =>
  source.enabled?.(queryFor(query, source)) ?? true;

export function syncSources(query: PaletteQuery): PaletteSource[] {
  return paletteSources().filter((source) => source.entries && isEnabled(source, query));
}

export function asyncSources(query: PaletteQuery): PaletteSource[] {
  return paletteSources().filter((source) => source.search && isEnabled(source, query));
}

export function collectSyncEntries(query: PaletteQuery): PaletteEntry[] {
  const out: PaletteEntry[] = [];
  for (const source of syncSources(query)) {
    const scoped = queryFor(query, source);
    try {
      if (source.entries) out.push(...source.entries(scoped).slice(0, scoped.limit));
    } catch {
      continue;
    }
  }
  return out;
}

export async function collectAsyncEntries(
  query: PaletteQuery,
  signal: AbortSignal,
): Promise<{ entries: PaletteEntry[]; failed: string[] }> {
  const eligible = asyncSources(query);
  const settled = await Promise.allSettled(
    eligible.map((source) => {
      const scoped = queryFor(query, source);
      if (!source.search) return Promise.resolve([]);
      return source.search(scoped, signal).then((entries) => entries.slice(0, scoped.limit));
    }),
  );

  const entries: PaletteEntry[] = [];
  const failed: string[] = [];
  settled.forEach((result, i) => {
    const source = eligible[i];
    if (!source) return;
    if (result.status === "fulfilled") entries.push(...result.value);
    else failed.push(source.id);
  });
  return { entries, failed };
}

export function dedupeEntries(entries: readonly PaletteEntry[]): PaletteEntry[] {
  const seenTargets = new Set<string>();
  const seenIds = new Set<string>();
  const out: PaletteEntry[] = [];
  for (const entry of entries) {
    if (seenIds.has(entry.id)) continue;
    const target = entry.dedupeKey ?? entry.id;
    if (seenTargets.has(target)) continue;
    seenIds.add(entry.id);
    seenTargets.add(target);
    out.push(entry);
  }
  return out;
}

export interface PaletteSection {
  group: PaletteGroup;
  entries: PaletteEntry[];
}

const topScore = (entries: readonly PaletteEntry[]): number =>
  entries.reduce((best, entry) => Math.max(best, entry.score), 0);

export function sectionsFor(entries: readonly PaletteEntry[]): PaletteSection[] {
  const byGroup = groupBy(entries, (entry) => entry.groupId);
  return paletteGroups()
    .flatMap((group) => {
      const grouped = byGroup[group.id];
      return grouped ? [{ group, entries: byScore(grouped) }] : [];
    })
    .sort((a, b) => topScore(b.entries) - topScore(a.entries) || a.group.order - b.group.order);
}
