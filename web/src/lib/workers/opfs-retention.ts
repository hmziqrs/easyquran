import type { TranslationCatalogueEntry } from "#lib/data/quran-types.js";

import { clearLastUsed, readLastUsedMap, stampLastUsed } from "./last-used";
import { deleteCachedArtifact, listCachedArtifacts, type CachedArtifactInfo } from "./opfs-cache";

export { clearLastUsed, readLastUsedMap, stampLastUsed };

const TTL_MS = 30 * 24 * 60 * 60 * 1000;
const CAP_COUNT = 128;
export const CAP_BYTES = 256 * 1024 * 1024;

function buildSizeLookup(catalogue?: readonly TranslationCatalogueEntry[]): Map<string, number> {
  const m = new Map<string, number>();
  if (!catalogue) return m;
  for (const entry of catalogue) {
    m.set(entry.id, entry.sizeBytes);
  }
  return m;
}

export interface PruneOptions {
  readonly pinnedArabicIds: readonly string[];
  readonly pinnedTranslationIds?: readonly string[];
  readonly catalogue?: readonly TranslationCatalogueEntry[];
  readonly inventory?: readonly CachedArtifactInfo[];
}

export interface PruneResult {
  readonly evicted: readonly string[];
}

let pruneInFlight: Promise<PruneResult> | null = null;

export function pruneTranslations(opts: PruneOptions): Promise<PruneResult> {
  if (pruneInFlight) return pruneInFlight;
  pruneInFlight = runPrune(opts).finally(() => {
    pruneInFlight = null;
  });
  return pruneInFlight;
}

export interface PruneCandidate {
  readonly id: string;
  readonly sizeBytes: number;
}

export function computeEvictions(
  candidates: readonly PruneCandidate[],
  lastUsed: ReadonlyMap<string, number>,
  sizeFor: ReadonlyMap<string, number>,
  now: number,
  pinnedIds: readonly string[] = [],
): string[] {
  const cutoff = now - TTL_MS;
  const pinned = new Set(pinnedIds);
  const ranked = candidates
    .filter((artifact) => !pinned.has(artifact.id))
    .map((a) => ({
      id: a.id,
      size: a.sizeBytes > 0 ? a.sizeBytes : (sizeFor.get(a.id) ?? 0),
      used: lastUsed.get(a.id) ?? 0,
    }))
    .sort((x, y) => x.used - y.used);

  let totalBytes = 0;
  for (const r of ranked) totalBytes += r.size;

  const evicted: string[] = [];
  for (const r of ranked) {
    const remaining = ranked.length - evicted.length;
    if (remaining <= CAP_COUNT && totalBytes <= CAP_BYTES && r.used >= cutoff) break;
    evicted.push(r.id);
    totalBytes -= r.size;
  }
  return evicted;
}

async function runPrune(opts: PruneOptions): Promise<PruneResult> {
  const artifacts = opts.inventory ?? (await listCachedArtifacts());
  if (artifacts.length === 0) return { evicted: [] };

  const lastUsed = await readLastUsedMap();
  const sizeFor = buildSizeLookup(opts.catalogue);
  const pinned = [...opts.pinnedArabicIds, ...(opts.pinnedTranslationIds ?? [])];
  const evictIds = computeEvictions(artifacts, lastUsed, sizeFor, Date.now(), pinned);
  if (evictIds.length === 0) return { evicted: Object.freeze([]) };

  const tagById = new Map(artifacts.map((a) => [a.id, a.tag]));
  const evicted: string[] = [];
  for (const id of evictIds) {
    await deleteCachedArtifact(id, tagById.get(id) ?? "");
    await clearLastUsed(id);
    evicted.push(id);
  }
  return { evicted: Object.freeze(evicted) };
}
