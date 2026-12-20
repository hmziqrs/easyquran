import type { ReadingText } from "#lib/stores/reading-text.svelte.js";

export const READING_QUICK_MAX = 8;

export interface ReadPick {
  readonly current: string | null;
  readonly quick: readonly string[];
  readonly onPick: (id: string) => void;
}

export function readingQuickPicks(
  routeTranslationId: string | null,
  recent: readonly string[],
  stackedIds: readonly string[],
): string[] {
  const out: string[] = [];
  for (const id of [routeTranslationId, ...recent, ...stackedIds]) {
    if (id !== null && !out.includes(id)) out.push(id);
  }
  return out.slice(0, READING_QUICK_MAX);
}

export function readingFlowId(
  text: ReadingText,
  savedId: string | null,
  routeTranslationId: string | null,
  pagePick: string | null,
  stackedIds: readonly string[],
): string | null {
  if (routeTranslationId !== null) return pagePick ?? routeTranslationId;
  if (text === "arabic") return null;
  return savedId ?? stackedIds[0] ?? null;
}
